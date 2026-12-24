// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Brings files into the open project.
use super::library::read_limited;
use super::{App, Job};
use crate::core::model::*;
use crate::core::readers::{self, Rich};
use crate::core::refi::count;
use crate::core::{media, subtitles};
use crate::db::{journal, ops, rows};
use crate::error::{AppError, Kind, Result};
use serde::Serialize;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const TEXTS: [&str; 5] = ["docx", "txt", "md", "rtf", "text"];
pub const TIMED: [&str; 2] = ["srt", "vtt"];
const MOST_TEXT: u64 = 200 << 20;

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Imported {
    pub ids: Vec<String>,
    pub notes: Vec<String>,
    pub problems: Vec<Problem>,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    pub file: String,
    pub message: String,
    pub hint: Option<String>,
}

fn ext(p: &Path) -> String {
    p.extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase()
}
fn stem(p: &Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "Untitled".into())
}

/// The text of a chapter or paper.
pub fn manuscript(path: &Path) -> Result<String> {
    if ext(path) == "tex" {
        return Ok(crate::core::draft::from_latex(&readers::plain(&read_limited(path, 20 << 20)?)?.0));
    }
    Ok(read_text(path)?.0.text)
}

/// Text of a document or subtitle file, with a note on anything the user should check.
pub fn read_text(path: &Path) -> Result<(Rich, Option<String>)> {
    let bytes = read_limited(path, MOST_TEXT)?;
    let e = ext(path);
    let mut note = None;
    let mut rich = match e.as_str() {
        "docx" => readers::docx::read(&bytes)?,
        "rtf" => readers::rtf::read(&bytes)?,
        _ => {
            let (text, encoding) = readers::plain(&bytes)?;
            if encoding != "UTF-8" {
                note = Some(format!("“{}” was read as {encoding}. Check that accents look right.", stem(path)));
            }
            if TIMED.contains(&e.as_str()) { subtitles::read(&text)? } else { Rich { text, ..Default::default() } }
        }
    };
    if rich.text.trim().is_empty() {
        return Err(AppError::format("This file has no text.").hint("If it is a scan, run text recognition in your scanner or PDF program first."));
    }
    if rich.sync.is_empty() {
        rich.sync = ops::sync_from_text(&rich.text);
    }
    Ok((rich, note))
}

impl App {
    /// Reads sizes, pages and sound from a file already copied into the project.
    pub fn describe(&self, s: &mut Source, body: &mut SourceBody, path: &Path, job: &Job) -> Result<()> {
        match s.kind.as_str() {
            "image" => {
                let (w, h) = media::image_size(path)?;
                (s.width, s.height) = (Some(w), Some(h));
            }
            "pdf" => {
                let t = self.pdf.read(path)?;
                s.pages = Some(t.pages.len() as i64);
                match &body.text {
                    None => (body.text, body.pages) = (Some(t.text), t.pages),
                    // Text from another program: find where each page begins in it.
                    Some(have) => {
                        let map = readers::pdf::align(&t.text, have);
                        let len = map.len() as i64;
                        let mut starts: Vec<i64> = vec![];
                        let mut at = 0usize;
                        for p in &t.pages {
                            while at < map.len() && map[at].is_none_or(|i| i64::from(i) < p.start) {
                                at += 1;
                            }
                            starts.push(at as i64);
                        }
                        if let Some(f) = starts.first_mut() {
                            *f = 0;
                        }
                        body.pages = t.pages.iter().enumerate().map(|(i, p)| Page { start: starts[i], end: starts.get(i + 1).copied().unwrap_or(len), ..p.clone() }).collect();
                    }
                }
            }
            "audio" | "video" => {
                if let Some(w) = media::wave(path, || job.going())? {
                    s.duration_ms = Some(w.ms);
                    std::fs::write(peaks_path(path), w.peaks)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub fn import_files(&self, paths: &[PathBuf], job: &Job) -> Result<Imported> {
        let (files, user, mut sort, names) = self.with(|s| {
            let next: f64 = s.db.query_row("SELECT COALESCE(MAX(sort), -1) + 1 FROM sources", [], |r| r.get(0))?;
            Ok((s.files(), s.project()?.user_id, next, rows::sources(&s.db)?.into_iter().map(|s| s.name.to_lowercase()).collect::<Vec<_>>()))
        })?;
        let mut out = Imported::default();
        let mut ready: Vec<(Source, SourceBody)> = vec![];
        // Media first, so a transcript with the same name finds its recording.
        let mut list: Vec<&PathBuf> = paths.iter().collect();
        list.sort_by_key(|p| TIMED.contains(&ext(p).as_str()) || TEXTS.contains(&ext(p).as_str()));
        let clean = |ready: &[(Source, SourceBody)]| {
            for f in ready.iter().filter_map(|r| r.0.file.as_ref()) {
                let p = files.join(f);
                let _ = std::fs::remove_file(peaks_path(&p));
                let _ = std::fs::remove_file(p);
            }
        };
        for (i, path) in list.iter().enumerate() {
            let shown = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            job.tell(Some(i as f32 / list.len() as f32), &shown);
            if !job.going() {
                clean(&ready);
                return Err(AppError::cancelled());
            }
            match self.one(path, &files, &mut ready, job) {
                Ok(notes) => out.notes.extend(notes),
                Err(e) if e.kind == Kind::Cancelled => {
                    clean(&ready);
                    return Err(e);
                }
                Err(e) => out.problems.push(Problem { file: shown, message: e.message, hint: e.hint }),
            }
        }
        // Back to the order in which the files were given.
        ready.sort_by_key(|r| paths.iter().position(|p| r.0.original_name.as_deref() == p.file_name().and_then(|n| n.to_str())));
        for (s, _) in &mut ready {
            s.sort = sort;
            sort += 1.0;
            s.created_by = Some(user.clone());
            if names.contains(&s.name.to_lowercase()) {
                out.notes.push(format!("There is already a source called “{}”.", s.name));
            }
        }
        out.ids = ready.iter().map(|r| r.0.id.clone()).collect();
        if !ready.is_empty() {
            let came = out.ids.clone();
            let names: Vec<String> = ready.iter().take(5).map(|r| format!("“{}”", r.0.name)).collect();
            let more = ready.len().saturating_sub(5);
            let what = format!("Added {}{}.", names.join(", "), if more > 0 { format!(" and {more} more") } else { String::new() });
            let label = format!("import of {}", count(ready.len(), "source", "sources"));
            let done = self.with(|s| s.noted(&label, |_| Ok(Some(journal::entry("source", what, came))), |db| ready.iter().try_for_each(|(s, b)| rows::insert_source(db, s, b)), |(), _| {}));
            if let Err(e) = done {
                clean(&ready);
                return Err(e);
            }
        }
        Ok(out)
    }

    fn one(&self, path: &Path, files: &Path, ready: &mut Vec<(Source, SourceBody)>, job: &Job) -> Result<Vec<String>> {
        let e = ext(path);
        let mut s = Source { id: new_id(), name: stem(path), original_name: path.file_name().map(|n| n.to_string_lossy().into_owned()), created: now(), modified: now(), ..Default::default() };
        let mut body = SourceBody::default();
        let mut notes = vec![];
        if TEXTS.contains(&e.as_str()) || TIMED.contains(&e.as_str()) {
            let (rich, note) = read_text(path)?;
            notes.extend(note);
            // A transcript belongs to the recording of the same name.
            if let Some((m, b)) = ready.iter_mut().find(|(m, b)| b.text.is_none() && matches!(m.kind.as_str(), "audio" | "video") && m.name.to_lowercase() == s.name.to_lowercase()) {
                (b.text, b.sync, b.marks) = (Some(rich.text), rich.sync, rich.marks);
                notes.push(format!("“{}” was added to the recording as its transcript.", s.original_name.unwrap_or_default()));
                let _ = m;
                return Ok(notes);
            }
            s.kind = "text".into();
            (body.text, body.sync, body.marks) = (Some(rich.text), rich.sync, rich.marks);
            ready.push((s, body));
            return Ok(notes);
        }
        s.kind = match e.as_str() {
            "pdf" => "pdf",
            x if media::IMAGES.contains(&x) => "image",
            x if media::AUDIO.contains(&x) => "audio",
            x if media::VIDEO.contains(&x) => "video",
            "doc" => return Err(AppError::format("Old Word files (.doc) cannot be read.").hint("Open it in Word and save it as DOCX.")),
            "qdpx" => return Err(AppError::format("This is a whole project, not a source.").hint("Use “Open REFI-QDA project” on the start page, or “Add a colleague's coding”.")),
            _ => return Err(AppError::format("This kind of file cannot be imported.").hint("Use DOCX, PDF, TXT, RTF, SRT, VTT, or a common picture, sound or video format.")),
        }
        .into();
        // Browsers cannot show TIFF, so it is kept as PNG.
        let tiff = matches!(e.as_str(), "tif" | "tiff");
        let name = format!("{}.{}", s.id, if tiff { "png" } else { &e });
        let to = files.join(&name);
        let work = (|| {
            if tiff {
                std::fs::write(&to, media::to_png(path)?)?;
            } else {
                copy(path, &to, job)?;
            }
            self.describe(&mut s, &mut body, &to, job)
        })();
        if let Err(e) = work {
            let _ = std::fs::remove_file(peaks_path(&to));
            let _ = std::fs::remove_file(&to);
            return Err(e);
        }
        if s.kind == "pdf" && body.text.as_ref().is_none_or(|t| t.trim().is_empty()) {
            notes.push(format!("“{}” holds pictures of pages without text. You can code areas, but not words.", s.name));
        }
        s.file = Some(name);
        ready.push((s, body));
        Ok(notes)
    }

    /// Text typed or pasted by the user.
    pub fn add_text(&self, name: &str, text: &str) -> Result<String> {
        let text = crate::core::anchor::Normalised::new(text).text;
        if text.trim().is_empty() {
            return Err(AppError::invalid("There is no text yet.").hint("Paste or type the text first."));
        }
        self.with(|s| {
            let user = s.project()?.user_id;
            let title = if name.trim().is_empty() { "Untitled text" } else { name.trim() };
            let what = format!("Added “{title}”.");
            s.noted("new text", |_| Ok(Some(journal::entry("source", what, vec![]))), |db| {
                let sort = db.query_row("SELECT COALESCE(MAX(sort), -1) + 1 FROM sources", [], |r| r.get(0))?;
                let src = Source { id: new_id(), kind: "text".into(), name: title.into(), created: now(), modified: now(), created_by: Some(user), sort, ..Default::default() };
                let sync = ops::sync_from_text(&text);
                rows::insert_source(db, &src, &SourceBody { text: Some(text), sync, ..Default::default() })?;
                Ok(src.id)
            }, |id, e| e.about.push(id.clone()))
        })
    }

    /// Gives a recording its transcript from a file.
    pub fn attach_transcript(&self, source: &str, path: &Path) -> Result<Vec<String>> {
        let (rich, note) = read_text(path)?;
        let timed = !rich.sync.is_empty();
        self.with(|s| {
            s.noted("transcript", |db| Ok(Some(journal::entry("source", format!("Added a transcript to “{}”.", rows::one_source(db, source)?.name), vec![source.into()]))), |db| {
                let src = rows::one_source(db, source)?;
                if !matches!(src.kind.as_str(), "audio" | "video") {
                    return Err(AppError::invalid("Only recordings can have a transcript."));
                }
                if ops::text(db, source)?.is_some_and(|t| !t.is_empty()) {
                    return Err(AppError::invalid("This recording already has a transcript.").hint("Edit it, or clear its text first."));
                }
                db.execute("DELETE FROM source_text WHERE source_id = ?", [source])?;
                db.execute("DELETE FROM sync WHERE source_id = ?", [source])?;
                rows::insert_body(db, source, &SourceBody { text: Some(rich.text), sync: rich.sync, marks: rich.marks, ..Default::default() })
            }, |(), _| {})
        })?;
        let mut notes: Vec<String> = note.into_iter().collect();
        if !timed {
            notes.push("No times were found in the transcript. Play the recording and press F8 at the start of a line to link them.".into());
        }
        Ok(notes)
    }

    /// Puts back a file that a source lost, for example one left out of a package.
    pub fn relink(&self, source: &str, path: &Path, job: &Job) -> Result<()> {
        let (mut src, mut body, files) = self.with(|s| Ok((rows::one_source(&s.db, source)?, SourceBody { text: ops::text(&s.db, source)?, ..rows::body(&s.db, source, false)? }, s.files())))?;
        let e = ext(path);
        let fits = match src.kind.as_str() {
            "pdf" => e == "pdf",
            "image" => media::IMAGES.contains(&e.as_str()),
            _ => media::AUDIO.contains(&e.as_str()) || media::VIDEO.contains(&e.as_str()),
        };
        if !fits {
            return Err(AppError::invalid("That file is of another kind than this source.").hint("Choose the original file."));
        }
        let name = format!("{}.{e}", new_id());
        let to = files.join(&name);
        copy(path, &to, job)?;
        if let Err(e) = self.describe(&mut src, &mut body, &to, job) {
            let _ = std::fs::remove_file(&to);
            return Err(e);
        }
        self.with(|s| {
            s.step("found file", |db| {
                db.execute(
                    "UPDATE sources SET file = ?2, width = ?3, height = ?4, duration_ms = ?5, pages = ?6 WHERE id = ?1",
                    rusqlite::params![source, name, src.width, src.height, src.duration_ms, src.pages],
                )?;
                if src.kind == "pdf" {
                    db.execute("DELETE FROM pages WHERE source_id = ?", [source])?;
                    let new_text = ops::text(db, source)?.is_none();
                    rows::insert_body(db, source, &SourceBody { text: if new_text { body.text } else { None }, pages: body.pages, ..Default::default() })?;
                }
                Ok(())
            })
        })
    }
}

pub fn peaks_path(p: &Path) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(".peaks");
    s.into()
}

fn copy(from: &Path, to: &Path, job: &Job) -> Result<()> {
    let mut r = std::fs::File::open(from)?;
    let all = r.metadata()?.len().max(1);
    let mut w = std::fs::File::create(to)?;
    let mut buf = vec![0u8; 1 << 20];
    let name = from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut done = 0u64;
    loop {
        job.check()?;
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        w.write_all(&buf[..n])?;
        done += n as u64;
        if all > 20 << 20 {
            job.tell(Some(done as f32 / all as f32), &format!("Copying {name}"));
        }
    }
    Ok(())
}
