// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! One SQLite file per project.
pub mod journal;
pub mod ops;
pub mod rows;
pub mod undo;

use crate::core::anchor::{Change, apply, map_pos, map_range, Stick};
use crate::core::model::*;
use crate::error::{AppError, Kind, Result};
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use undo::{History, HistoryState};

pub const FILE: &str = "project.loom";
const VERSION: i64 = 2;

/// Everything analysis needs, kept until the next change.
pub struct Snapshot {
    pub whole: Whole,
    pub docs: HashMap<String, Arc<Doc>>,
}

pub struct Store {
    pub db: Connection,
    pub dir: PathBuf,
    pub history: History,
    snapshot: Option<Arc<Snapshot>>,
    docs: HashMap<String, (i64, Arc<Doc>)>,
}

fn connect(path: &Path) -> Result<Connection> {
    let db = Connection::open(path)?;
    db.busy_timeout(Duration::from_secs(5))?;
    db.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA foreign_keys = ON;")?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version > VERSION {
        return Err(AppError::new(Kind::Data, "This project was saved by a newer version of Themeloom.").hint("Update Themeloom, then open it again."));
    }
    if version < 1 {
        db.execute_batch(&format!("BEGIN; {} PRAGMA user_version = 1; COMMIT;", include_str!("schema.sql")))?;
    }
    if version < 2 {
        db.execute_batch(&format!("BEGIN; {} PRAGMA user_version = 2; COMMIT;", include_str!("schema2.sql")))?;
    }
    undo::install(&db)?;
    Ok(db)
}

pub fn words(text: &str) -> i64 {
    use unicode_segmentation::UnicodeSegmentation;
    text.unicode_words().count() as i64
}

/// The two-letter mark shown next to a coder's work.
pub fn initials(name: &str) -> String {
    let mut parts = name.split_whitespace().filter_map(|w| w.chars().find(|c| c.is_alphanumeric()));
    let first = parts.next();
    let last = parts.next_back();
    first.into_iter().chain(last).flat_map(char::to_uppercase).collect()
}

impl Store {
    pub fn open(dir: &Path) -> Result<Self> {
        let path = dir.join(FILE);
        if !path.is_file() {
            return Err(AppError::gone("project"));
        }
        let store = Self { db: connect(&path)?, dir: dir.into(), history: History::default(), snapshot: None, docs: HashMap::new() };
        // Reads the project row, so a damaged file is reported now and not later.
        store.project()?;
        Ok(store)
    }

    /// Creates a project folder from a complete record set.
    pub fn create(dir: &Path, whole: &Whole) -> Result<Self> {
        std::fs::create_dir_all(dir.join("files"))?;
        let mut db = connect(&dir.join(FILE))?;
        let tx = db.transaction()?;
        rows::insert_whole(&tx, whole)?;
        tx.commit()?;
        Ok(Self { db, dir: dir.into(), history: History::default(), snapshot: None, docs: HashMap::new() })
    }

    pub fn files(&self) -> PathBuf {
        self.dir.join("files")
    }

    pub fn project(&self) -> Result<Project> {
        rows::project(&self.db)
    }

    /// One undoable step.
    pub fn step<T>(&mut self, label: &str, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        self.snapshot = None;
        self.history.step(&mut self.db, label, f)
    }
    /// A step that is also written into the journal. `draft` looks at things as they were before.
    pub fn noted<T>(&mut self, label: &str, draft: impl FnOnce(&Connection) -> Result<Option<Entry>>, f: impl FnOnce(&Connection) -> Result<T>, finish: impl FnOnce(&T, &mut Entry)) -> Result<T> {
        let mut entry = None;
        let out = self.step(label, |db| {
            let draft = draft(db)?;
            let out = f(db)?;
            if let Some(mut e) = draft {
                finish(&out, &mut e);
                entry = journal::write(db, e)?;
            }
            Ok(out)
        })?;
        if let Some(e) = entry {
            self.history.tie(e);
        }
        Ok(out)
    }
    pub fn mutate(&mut self, op: ops::Op) -> Result<ops::Done> {
        let label = op.label();
        let looked = op.clone();
        self.noted(&label, |db| journal::draft(db, &looked), |db| op.run(db), |done, e| e.about.extend(done.id.clone()))
    }
    pub fn give_reason(&mut self, seq: i64, reason: &str) -> Result<()> {
        self.snapshot = None;
        let n = self.db.execute("UPDATE journal SET reason = ?2 WHERE seq = ?1", params![seq, reason])?;
        if n == 0 { Err(AppError::gone("decision")) } else { Ok(()) }
    }
    pub fn undo(&mut self) -> Result<Option<String>> {
        self.snapshot = None;
        self.docs.clear();
        self.history.undo(&mut self.db)
    }
    pub fn redo(&mut self) -> Result<Option<String>> {
        self.snapshot = None;
        self.docs.clear();
        self.history.redo(&mut self.db)
    }
    pub fn history(&self) -> HistoryState {
        self.history.state()
    }

    pub fn doc(&mut self, source: &str) -> Result<Option<Arc<Doc>>> {
        let rev: Option<i64> = self.db.query_row("SELECT rev FROM source_text WHERE source_id = ?", [source], |r| r.get(0)).optional()?;
        let Some(rev) = rev else { return Ok(None) };
        if let Some((r, d)) = self.docs.get(source)
            && *r == rev
        {
            return Ok(Some(d.clone()));
        }
        let text: String = self.db.query_row("SELECT text FROM source_text WHERE source_id = ?", [source], |r| r.get(0))?;
        let doc = Doc::new(text);
        self.docs.insert(source.into(), (rev, doc.clone()));
        Ok(Some(doc))
    }

    /// The whole project in memory. Texts are shared with the cache.
    pub fn snapshot(&mut self) -> Result<Arc<Snapshot>> {
        if let Some(s) = &self.snapshot {
            return Ok(s.clone());
        }
        let whole = rows::load(&self.db, false)?;
        let mut docs = HashMap::new();
        for s in &whole.sources {
            if let Some(d) = self.doc(&s.id)? {
                docs.insert(s.id.clone(), d);
            }
        }
        let s = Arc::new(Snapshot { whole, docs });
        self.snapshot = Some(s.clone());
        Ok(s)
    }

    /// Copies the database into `backups`, keeping the newest twelve.
    pub fn back_up(&self) -> Result<PathBuf> {
        let folder = self.dir.join("backups");
        std::fs::create_dir_all(&folder)?;
        // Two versions within one second must not share a name.
        let mut at = chrono::Local::now();
        let mut to;
        loop {
            to = folder.join(format!("{}.loom", at.format("%Y-%m-%d %H%M%S")));
            if !to.exists() {
                break;
            }
            at += chrono::Duration::seconds(1);
        }
        self.db.execute("VACUUM main INTO ?", [to.to_string_lossy()])?;
        let mut all = backups(&self.dir);
        while all.len() > 12 {
            let _ = std::fs::remove_file(all.remove(all.len() - 1));
        }
        Ok(to)
    }

    pub fn close(self) {
        let _ = self.db.execute_batch("PRAGMA wal_checkpoint(TRUNCATE); PRAGMA optimize;");
    }
}

/// Saved versions, newest first.
pub fn backups(dir: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir.join("backups"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "loom"))
        .collect();
    all.sort();
    all.reverse();
    all
}

/// Replaces text and moves every position that points into it.
pub fn edit_text(db: &Connection, source: &str, changes: &[Change]) -> Result<()> {
    let old: String = db
        .query_row("SELECT text FROM source_text WHERE source_id = ?", [source], |r| r.get(0))
        .optional()?
        .ok_or_else(|| AppError::gone("text"))?;
    let new = apply(&old, changes).ok_or_else(|| {
        AppError::invalid("This edit does not match the saved text.").hint("Close and reopen the source, then make the edit again.")
    })?;
    if new == old {
        return Ok(());
    }
    db.execute(
        "UPDATE source_text SET text = ?2, rev = rev + 1, words = ?3 WHERE source_id = ?1",
        params![source, new, words(&new)],
    )?;
    db.execute("UPDATE sources SET modified = ?2 WHERE id = ?1", params![source, now()])?;
    move_rows(db, "selections", "id", source, changes)?;
    move_rows(db, "marks", "id", source, changes)?;
    let points: Vec<(String, i64)> = db
        .prepare_cached("SELECT id, pos FROM sync WHERE source_id = ?")?
        .query_map([source], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, pos) in points {
        let to = map_pos(changes, pos as usize, Stick::Right) as i64;
        if to != pos {
            db.execute("UPDATE sync SET pos = ?2 WHERE id = ?1", params![id, to])?;
        }
    }
    let pages: Vec<(i64, i64, i64)> = db
        .prepare_cached("SELECT id, start, end FROM pages WHERE source_id = ?")?
        .query_map([source], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, a, b) in pages {
        let (na, nb) = (map_pos(changes, a as usize, Stick::Left), map_pos(changes, b as usize, Stick::Right));
        db.execute("UPDATE pages SET start = ?2, end = ?3 WHERE id = ?1", params![id, na as i64, nb as i64])?;
    }
    Ok(())
}

fn move_rows(db: &Connection, table: &str, id: &str, source: &str, changes: &[Change]) -> Result<()> {
    type Row = (rusqlite::types::Value, i64, i64, bool);
    let region = if table == "selections" { "x1 IS NOT NULL OR t1 IS NOT NULL" } else { "0" };
    let list: Vec<Row> = db
        .prepare(&format!("SELECT {id}, start, end, {region} FROM {table} WHERE source_id = ? AND start IS NOT NULL"))?
        .query_map([source], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (key, a, b, keeps) in list {
        match map_range(changes, a as usize, b as usize) {
            Some((x, y)) if (x as i64, y as i64) != (a, b) => {
                db.execute(&format!("UPDATE {table} SET start = ?2, end = ?3 WHERE {id} = ?1"), params![key, x as i64, y as i64])?;
            }
            Some(_) => {}
            // A PDF area or a stretch of time still means something without its words.
            None if keeps => {
                db.execute(&format!("UPDATE {table} SET start = NULL, end = NULL WHERE {id} = ?1"), [key])?;
            }
            None => {
                db.execute(&format!("DELETE FROM {table} WHERE {id} = ?1"), [key])?;
            }
        }
    }
    Ok(())
}
