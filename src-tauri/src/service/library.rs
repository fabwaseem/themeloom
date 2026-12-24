// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Projects on disk: one folder each, never changed without a copy to go back to.
use super::{App, Job, safe_name};
use crate::core::model::*;
use crate::core::refi;
use crate::db::{FILE, Store, backups, initials, rows};
use crate::error::{AppError, Kind, Result};
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use std::collections::HashSet;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    /// The folder's name.
    pub id: String,
    pub name: String,
    pub description: String,
    pub modified: String,
    pub sample: bool,
    pub sources: i64,
    pub codes: i64,
    pub codings: i64,
    /// Colours of its largest codes, for the little cloth on the card.
    pub threads: Vec<String>,
    pub problem: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    pub id: String,
    pub when: String,
    pub sources: i64,
    pub codings: i64,
}

fn peek(path: &Path) -> Result<Connection> {
    Ok(Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX)?)
}

fn card(id: &str, dir: &Path) -> Card {
    let read = || -> Result<Card> {
        let db = peek(&dir.join(FILE))?;
        let p = rows::project(&db)?;
        let n = |t: &str| db.query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get::<_, i64>(0));
        Ok(Card {
            id: id.into(),
            name: p.name,
            description: p.description,
            modified: p.modified,
            sample: p.sample,
            sources: n("sources")?,
            codes: n("codes")?,
            codings: n("codings")?,
            threads: rows::all(&db, "SELECT c.colour FROM codes c JOIN codings k ON k.code_id = c.id GROUP BY c.id ORDER BY COUNT(*) DESC LIMIT 12", [], |r| r.get(0))?,
            problem: None,
        })
    };
    read().unwrap_or_else(|e| Card {
        id: id.into(),
        name: "Damaged project".into(),
        description: String::new(),
        modified: String::new(),
        sample: false,
        sources: 0,
        codes: 0,
        codings: 0,
        threads: vec![],
        problem: Some(e.message),
    })
}

/// Only plain folder names, so an id can never lead out of the projects folder.
fn plain(id: &str) -> Result<&str> {
    if !id.is_empty() && id.len() <= 80 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') { Ok(id) } else { Err(AppError::gone("project")) }
}

impl App {
    pub fn project_dir(&self, id: &str) -> Result<PathBuf> {
        Ok(self.dir.join("projects").join(plain(id)?))
    }
    fn removed_dir(&self) -> PathBuf {
        self.dir.join("removed")
    }

    fn cards(dir: &Path) -> Vec<Card> {
        let mut out: Vec<Card> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().join(FILE).is_file())
            .map(|e| card(&e.file_name().to_string_lossy(), &e.path()))
            .collect();
        out.sort_by(|a, b| b.modified.cmp(&a.modified));
        out
    }
    pub fn projects(&self) -> Vec<Card> {
        Self::cards(&self.dir.join("projects"))
    }
    pub fn removed(&self) -> Vec<Card> {
        Self::cards(&self.removed_dir())
    }

    pub fn coder(&self) -> User {
        let name = self.settings().coder.trim().to_string();
        let name = if name.is_empty() { "Me".to_string() } else { name };
        User { id: new_id(), initials: initials(&name), name }
    }

    pub fn create_project(&self, name: &str, description: &str) -> Result<String> {
        let name = name.trim();
        if name.is_empty() {
            return Err(AppError::invalid("The project needs a name.").hint("Type a name and try again."));
        }
        let user = self.coder();
        let id = new_id();
        let whole = Whole {
            project: Project { id: id.clone(), name: name.into(), description: description.trim().into(), created: now(), modified: now(), user_id: user.id.clone(), sample: false },
            users: vec![user],
            ..Default::default()
        };
        self.add_project(&id, &whole)?;
        Ok(id)
    }

    /// Writes a whole project. Nothing stays behind when it fails.
    pub fn add_project(&self, id: &str, whole: &Whole) -> Result<()> {
        let dir = self.project_dir(id)?;
        match Store::create(&dir, whole) {
            Ok(s) => {
                s.close();
                Ok(())
            }
            Err(e) => {
                let _ = std::fs::remove_dir_all(&dir);
                Err(e)
            }
        }
    }

    pub fn open_project(&self, id: &str) -> Result<()> {
        let dir = self.project_dir(id)?;
        self.close_project()?;
        let store = Store::open(&dir)?;
        // One saved version for each day of work.
        let newest = backups(&dir).first().and_then(|p| Some(p.file_stem()?.to_string_lossy().into_owned())).unwrap_or_default();
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        let any: bool = store.db.query_row("SELECT EXISTS(SELECT 1 FROM sources)", [], |r| r.get(0))?;
        if any && !newest.starts_with(&today)
            && let Err(e) = store.back_up()
        {
            tracing::warn!("backup: {}", e.message);
        }
        clear_unused(&store);
        *self.hold() = Some(store);
        self.change_settings(|s| s.last_project = Some(id.into()))?;
        Ok(())
    }

    pub fn close_project(&self) -> Result<()> {
        if let Some(s) = self.hold().take() {
            s.close();
        }
        self.pdf.forget();
        self.forget_draft();
        Ok(())
    }

    pub fn leave_project(&self) -> Result<()> {
        self.close_project()?;
        self.change_settings(|s| s.last_project = None)?;
        Ok(())
    }

    /// Moves a project aside. It can be brought back until it is deleted for good.
    pub fn remove_project(&self, id: &str) -> Result<()> {
        let from = self.project_dir(id)?;
        if self.hold().as_ref().is_some_and(|s| s.dir == from) {
            self.leave_project()?;
        }
        std::fs::create_dir_all(self.removed_dir())?;
        std::fs::rename(&from, self.removed_dir().join(id))?;
        Ok(())
    }
    pub fn restore_project(&self, id: &str) -> Result<()> {
        std::fs::rename(self.removed_dir().join(plain(id)?), self.project_dir(id)?)?;
        Ok(())
    }
    pub fn delete_removed(&self, id: &str) -> Result<()> {
        let dir = self.removed_dir().join(plain(id)?);
        if !dir.join(FILE).is_file() {
            return Err(AppError::gone("project"));
        }
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }

    pub fn backups(&self) -> Result<Vec<Backup>> {
        self.with(|s| {
            Ok(backups(&s.dir)
                .iter()
                .filter_map(|p| {
                    let db = peek(p).ok()?;
                    let n = |t: &str| db.query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get::<_, i64>(0)).ok();
                    let id = p.file_stem()?.to_string_lossy().into_owned();
                    let when = chrono::NaiveDateTime::parse_from_str(&id, "%Y-%m-%d %H%M%S").ok()?.format("%Y-%m-%dT%H:%M:%S").to_string();
                    Some(Backup { when, sources: n("sources")?, codings: n("codings")?, id })
                })
                .collect())
        })
    }

    /// Goes back to a saved version. The present state is saved first.
    pub fn restore_backup(&self, id: &str) -> Result<()> {
        let mut open = self.hold();
        let store = open.as_ref().ok_or_else(|| AppError::gone("project"))?;
        let dir = store.dir.clone();
        let from = backups(&dir).into_iter().find(|p| p.file_stem().is_some_and(|s| s.to_string_lossy() == id)).ok_or_else(|| AppError::gone("saved version"))?;
        // Read it before anything changes, because saving may drop the oldest version.
        let bytes = std::fs::read(&from)?;
        drop(peek(&from).and_then(|db| rows::project(&db))?);
        store.back_up()?;
        if let Some(s) = open.take() {
            s.close();
        }
        for end in ["-wal", "-shm"] {
            let _ = std::fs::remove_file(dir.join(format!("{FILE}{end}")));
        }
        let tmp = dir.join("restore.tmp");
        std::fs::write(&tmp, bytes)?;
        std::fs::rename(&tmp, dir.join(FILE))?;
        *open = Some(Store::open(&dir)?);
        Ok(())
    }

    // ------------------------------------------------------------ exchange

    pub fn import_project(&self, path: &Path, job: &Job) -> Result<(String, refi::Report)> {
        job.tell(None, "Reading the package");
        let id = new_id();
        let dir = self.project_dir(&id)?;
        std::fs::create_dir_all(dir.join("files"))?;
        let work = || -> Result<refi::Report> {
            let (mut whole, report) = refi::read_project(path, &dir.join("files"))?;
            job.check()?;
            self.complete(&mut whole, &dir.join("files"), job)?;
            // Themeloom's own sample keeps its mark only on this PC.
            whole.project.sample = false;
            whole.project.id = id.clone();
            let from = if report.origin.is_empty() { "a REFI-QDA file".to_string() } else { format!("a file made with {}", report.origin) };
            let earlier = if whole.journal.is_empty() { " Decisions made before that are not in the file." } else { "" };
            whole.journal.push(Entry { at: now(), kind: "project".into(), what: format!("Imported the project from {from}.{earlier}"), ..Default::default() });
            Store::create(&dir, &whole)?.close();
            Ok(report)
        };
        work().map(|r| (id, r)).inspect_err(|_| {
            let _ = std::fs::remove_dir_all(&dir);
        })
    }

    /// Looks up what a package does not say: picture sizes, page places and the waveform.
    fn complete(&self, w: &mut Whole, files: &Path, job: &Job) -> Result<()> {
        let n = w.sources.len().max(1);
        for (i, s) in w.sources.iter_mut().enumerate() {
            job.check()?;
            job.tell(Some(i as f32 / n as f32), &format!("Preparing {}", s.name));
            let Some(path) = s.file.as_ref().map(|f| files.join(f)).filter(|p| p.is_file()) else { continue };
            let body = w.bodies.entry(s.id.clone()).or_default();
            if let Err(e) = self.describe(s, body, &path, job) {
                if e.kind == Kind::Cancelled {
                    return Err(e);
                }
                // The coding is still worth having when a picture or PDF cannot be read here.
                tracing::warn!("{}: {}", s.name, e.message);
            }
        }
        Ok(())
    }

    pub fn export_project(&self, to: &Path, job: &Job) -> Result<refi::Report> {
        let (whole, files) = self.with(|s| Ok((rows::load(&s.db, true)?, s.files())))?;
        let tmp = to.with_extension("qdpx.part");
        let out = refi::write_project(&whole, &files, &tmp, |at| {
            job.tell(Some(at), "Packing the project");
            job.going()
        })
        .and_then(|r| {
            std::fs::rename(&tmp, to)?;
            Ok(r)
        });
        if out.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        out
    }

    /// Every project as REFI-QDA, plus the settings, in one zip.
    pub fn export_everything(&self, to: &Path, job: &Job) -> Result<usize> {
        let tmp = to.with_extension("zip.part");
        let work = || -> Result<usize> {
            let cards: Vec<Card> = self.projects().into_iter().filter(|c| c.problem.is_none()).collect();
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&tmp)?);
            let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored).large_file(true);
            let mut used = HashSet::new();
            for (i, c) in cards.iter().enumerate() {
                job.check()?;
                job.tell(Some(i as f32 / cards.len().max(1) as f32), &format!("Packing {}", c.name));
                let dir = self.project_dir(&c.id)?;
                let part = dir.join("export.tmp");
                let whole = rows::load(&peek(&dir.join(FILE))?, true)?;
                let done = refi::write_project(&whole, &dir.join("files"), &part, |_| job.going()).and_then(|_| {
                    let mut name = safe_name(&c.name);
                    while !used.insert(name.to_lowercase()) {
                        name.push('+');
                    }
                    zip.start_file(format!("{name}.qdpx"), stored)?;
                    std::io::copy(&mut std::fs::File::open(&part)?, &mut zip)?;
                    Ok(())
                });
                let _ = std::fs::remove_file(&part);
                done?;
            }
            zip.start_file("settings.json", stored)?;
            zip.write_all(serde_json::to_string_pretty(&self.settings()).map_err(std::io::Error::other)?.as_bytes())?;
            zip.finish()?.sync_all()?;
            std::fs::rename(&tmp, to)?;
            Ok(cards.len())
        };
        work().inspect_err(|_| {
            let _ = std::fs::remove_file(&tmp);
        })
    }
}

/// Files of removed sources go once no saved version needs them.
fn clear_unused(store: &Store) {
    let run = || -> Result<()> {
        let names = |db: &Connection| rows::all(db, "SELECT file FROM sources WHERE file IS NOT NULL", [], |r| r.get::<_, String>(0));
        let mut used: HashSet<String> = names(&store.db)?.into_iter().collect();
        let loose = |used: &HashSet<String>| -> Vec<PathBuf> {
            let keep = |p: &PathBuf| {
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                used.contains(&name) || used.contains(name.trim_end_matches(".peaks"))
            };
            std::fs::read_dir(store.files()).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file() && !keep(p)).collect()
        };
        if loose(&used).is_empty() {
            return Ok(());
        }
        for b in backups(&store.dir) {
            used.extend(names(&peek(&b)?)?);
        }
        for p in loose(&used) {
            std::fs::remove_file(p)?;
        }
        Ok(())
    };
    if let Err(e) = run() {
        tracing::warn!("unused files were kept: {}", e.message);
    }
}

/// Reads a small file with a limit, so a wrong choice cannot fill the memory.
pub fn read_limited(path: &Path, most: u64) -> Result<Vec<u8>> {
    let f = std::fs::File::open(path)?;
    if f.metadata()?.len() > most {
        return Err(AppError::format(format!("This file is larger than {} MB, which is too large for text.", most >> 20)).hint("Split it into smaller files."));
    }
    let mut b = vec![];
    f.take(most).read_to_end(&mut b)?;
    Ok(b)
}
