// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! What the window may ask for. Each command checks its input and hands over.
use crate::core::agreement::{AgreementQuery, Comparison};
use crate::core::analysis::*;
use crate::core::draft::{self, Checked};
use crate::core::model::*;
use crate::core::readers::pdf::align;
use crate::core::refi;
use crate::core::trail::{FindingCard, Growth, Story};
use crate::core::search::{FindQuery, Found, hit};
use crate::db::ops::{self, Done, Op, Swap};
use crate::db::undo::HistoryState;
use crate::db::{journal, rows, words};
use crate::error::{AppError, Result};
use crate::service::assist::{Ask, Suggested, check_url};
use crate::service::import::{self, Imported, TEXTS, TIMED, peaks_path};
use crate::service::library::{Backup, Card};
use crate::service::pack::{PackOptions, numbers};
use crate::service::report::Wanted;
use crate::service::settings::Settings;
use crate::service::{App, Progress, safe_name};
use crate::{core::media, update};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::ipc::{Channel, Response};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder};
use tauri_plugin_opener::OpenerExt;

type S<'a> = State<'a, Arc<App>>;

/// Runs file and database work away from the window's thread.
async fn run<T: Send + 'static>(app: &S<'_>, f: impl FnOnce(&App) -> Result<T> + Send + 'static) -> Result<T> {
    let a = Arc::clone(app);
    tauri::async_runtime::spawn_blocking(move || f(&a)).await.map_err(|e| AppError::invalid("Something went wrong inside Themeloom.").hint("Your last saved change is safe. Try again, or restart the app.").detail(e))?
}

async fn long<T: Send + 'static>(app: &S<'_>, id: String, events: Channel<Progress>, f: impl FnOnce(&App, &crate::service::Job) -> Result<T> + Send + 'static) -> Result<T> {
    let job = app.job(&id, move |p| {
        let _ = events.send(p);
    });
    let out = run(app, move |a| f(a, &job)).await;
    app.job_done(&id);
    out
}

fn ask<T: Send + 'static>(app: &App, f: impl FnOnce(&Ctx) -> T) -> Result<T> {
    let snap = app.with(|s| s.snapshot())?;
    Ok(f(&Ctx::new(&snap.whole, &snap.docs)))
}

// -------------------------------------------------------------------- app

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    version: &'static str,
    data_dir: String,
    settings: Settings,
    updates: bool,
    open: Option<String>,
    dyes: Vec<(&'static str, &'static str)>,
}

fn info_of(a: &App) -> Info {
    Info {
        version: env!("CARGO_PKG_VERSION"),
        data_dir: a.dir.display().to_string(),
        settings: a.settings(),
        updates: update::ENABLED,
        open: a.hold().as_ref().and_then(|s| Some(s.dir.file_name()?.to_string_lossy().into_owned())),
        dyes: DYES.to_vec(),
    }
}

#[tauri::command]
pub async fn app_info(app: S<'_>) -> Result<Info> {
    run(&app, |a| Ok(info_of(a))).await
}

#[tauri::command]
pub async fn save_settings(app: S<'_>, settings: Settings) -> Result<()> {
    run(&app, move |a| {
        if settings.assist.on && settings.assist.provider == "openai" {
            check_url(&settings.assist.openai_url)?;
        }
        a.change_settings(|s| {
            // This belongs to the app and cannot be changed from the window.
            *s = Settings { last_project: s.last_project.take(), ..settings };
            s.text_size = s.text_size.clamp(13.0, 28.0);
        })?;
        Ok(())
    })
    .await
}

/// Opens one of the app's own pages. The window cannot name another address.
#[tauri::command]
pub async fn open_page(handle: AppHandle, page: String) -> Result<()> {
    if page == "notices" {
        let packed = handle.path().resource_dir().map(|d| d.join("NOTICES.txt")).unwrap_or_default();
        return handle.opener().open_path(packed.display().to_string(), None::<&str>).map_err(|e| {
            AppError::invalid("The list of licences could not be opened.").hint("Open NOTICES.txt in the folder where Themeloom is installed.").detail(e)
        });
    }
    let url = match page.as_str() {
        "ollama" => "https://ollama.com/download",
        "maker" => "https://fabwaseem.com/",
        "source" => "https://github.com/fabwaseem/themeloom",
        "licence" => "https://www.gnu.org/licenses/agpl-3.0.html",
        "refi" => "https://www.qdasoftware.org",
        _ => return Err(AppError::gone("page")),
    };
    handle.opener().open_url(url, None::<&str>).map_err(|e| AppError::invalid("The browser could not be opened.").hint(format!("Open {url} yourself.")).detail(e))
}

#[tauri::command]
pub async fn show_data_folder(app: S<'_>, handle: AppHandle) -> Result<()> {
    handle.opener().open_path(app.dir.display().to_string(), None::<&str>).map_err(|e| AppError::invalid("The folder could not be opened.").hint(app.dir.display().to_string()).detail(e))
}
#[tauri::command]
pub async fn show_file(app: S<'_>, handle: AppHandle, path: String) -> Result<()> {
    let p = app.chosen(&path)?;
    handle.opener().reveal_item_in_dir(p).map_err(|e| AppError::invalid("The folder could not be opened.").hint(path).detail(e))
}

#[tauri::command]
pub async fn check_update(handle: AppHandle) -> Result<Option<update::Update>> {
    update::check(&handle).await
}
#[tauri::command]
pub async fn install_update(app: S<'_>, handle: AppHandle) -> Result<()> {
    app.close_project()?;
    update::install(&handle).await
}

// -------------------------------------------------------------------- files

/// In debug builds a test names the next files by writing their paths, one on each line,
/// into the file that `THEMELOOM_TEST_PICK` points to.
fn test_pick() -> Option<Vec<PathBuf>> {
    if !cfg!(debug_assertions) {
        return None;
    }
    let text = std::fs::read_to_string(std::env::var_os("THEMELOOM_TEST_PICK")?).ok()?;
    Some(text.lines().map(str::trim).filter(|l| !l.is_empty()).map(PathBuf::from).collect())
}

fn filters(kind: &str) -> Vec<(&'static str, Vec<&'static str>)> {
    let media: Vec<&str> = [&media::AUDIO[..], &media::VIDEO[..]].concat();
    let texts: Vec<&str> = [&TEXTS[..], &TIMED[..]].concat();
    match kind {
        "sources" => vec![
            ("All sources", [&texts[..], &["pdf"], &media::IMAGES[..], &media[..]].concat()),
            ("Texts and transcripts", [&texts[..], &["pdf"]].concat()),
            ("Pictures", media::IMAGES.to_vec()),
            ("Recordings", media),
        ],
        "transcript" => vec![("Transcripts", texts)],
        "pdf" => vec![("PDF", vec!["pdf"])],
        "image" => vec![("Pictures", media::IMAGES.to_vec())],
        "audio" | "video" => vec![("Recordings", media)],
        "qdpx" => vec![("REFI-QDA project", vec!["qdpx"])],
        "qdc" => vec![("REFI-QDA codebook", vec!["qdc"])],
        "report" => vec![("Word document", vec!["docx"]), ("Excel workbook", vec!["xlsx"]), ("CSV", vec!["csv"])],
        "table" => vec![("Excel workbook", vec!["xlsx"]), ("CSV", vec!["csv"]), ("Word document", vec!["docx"])],
        "docx" => vec![("Word document", vec!["docx"])],
        "xlsx" => vec![("Excel workbook", vec!["xlsx"])],
        "csv" => vec![("CSV", vec!["csv"])],
        "draft" => vec![("Manuscripts", vec!["docx", "rtf", "txt", "md", "tex"])],
        "html" => vec![("Web page", vec!["html"])],
        "zip" => vec![("Zip archive", vec!["zip"])],
        _ => vec![("All files", vec!["*"])],
    }
}

fn dialog(handle: &AppHandle, kind: &str) -> FileDialogBuilder<tauri::Wry> {
    let mut d = handle.dialog().file();
    if let Some(w) = handle.get_webview_window("main") {
        d = d.set_parent(&w);
    }
    for (label, ext) in filters(kind) {
        d = d.add_filter(label, &ext);
    }
    d
}

#[tauri::command]
pub async fn pick_files(app: S<'_>, handle: AppHandle, kind: String, many: bool) -> Result<Vec<String>> {
    let picked = match test_pick() {
        Some(p) => p,
        None => {
            let (tx, rx) = tokio::sync::oneshot::channel();
            let d = dialog(&handle, &kind);
            if many {
                d.pick_files(move |p| drop(tx.send(p.unwrap_or_default())));
            } else {
                d.pick_file(move |p| drop(tx.send(p.into_iter().collect())));
            }
            rx.await.unwrap_or_default().into_iter().filter_map(|p| p.into_path().ok()).collect()
        }
    };
    picked.iter().for_each(|p| app.choose(p));
    Ok(picked.iter().map(|p| p.display().to_string()).collect())
}

#[tauri::command]
pub async fn pick_save(app: S<'_>, handle: AppHandle, kind: String, name: String) -> Result<Option<String>> {
    let picked = match test_pick() {
        Some(p) => p.into_iter().next(),
        None => {
            let (tx, rx) = tokio::sync::oneshot::channel();
            dialog(&handle, &kind).set_file_name(safe_name(&name)).save_file(move |p| drop(tx.send(p)));
            rx.await.ok().flatten().and_then(|p| p.into_path().ok())
        }
    };
    if let Some(p) = &picked {
        app.choose(p);
    }
    Ok(picked.map(|p| p.display().to_string()))
}

#[tauri::command]
pub fn cancel(app: S<'_>, job: String) {
    app.cancel(&job);
}

// -------------------------------------------------------------------- library

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Library {
    projects: Vec<Card>,
    removed: Vec<Card>,
}
#[tauri::command]
pub async fn library(app: S<'_>) -> Result<Library> {
    run(&app, |a| Ok(Library { projects: a.projects(), removed: a.removed() })).await
}
#[tauri::command]
pub async fn create_project(app: S<'_>, name: String, description: String, coder: String) -> Result<String> {
    run(&app, move |a| {
        if !coder.trim().is_empty() {
            a.change_settings(|s| s.coder = coder.trim().chars().take(80).collect())?;
        }
        let id = a.create_project(&name, &description)?;
        a.open_project(&id)?;
        Ok(id)
    })
    .await
}
#[tauri::command]
pub async fn create_sample(app: S<'_>, job: String, events: Channel<Progress>) -> Result<String> {
    long(&app, job, events, |a, j| {
        let id = a.create_sample(j)?;
        a.open_project(&id)?;
        Ok(id)
    })
    .await
}
#[tauri::command]
pub async fn open_project(app: S<'_>, id: String) -> Result<()> {
    run(&app, move |a| a.open_project(&id)).await
}
#[tauri::command]
pub async fn close_project(app: S<'_>) -> Result<()> {
    run(&app, |a| a.leave_project()).await
}
#[tauri::command]
pub async fn remove_project(app: S<'_>, id: String) -> Result<()> {
    run(&app, move |a| a.remove_project(&id)).await
}
#[tauri::command]
pub async fn restore_project(app: S<'_>, id: String) -> Result<()> {
    run(&app, move |a| a.restore_project(&id)).await
}
#[tauri::command]
pub async fn delete_removed(app: S<'_>, id: String) -> Result<()> {
    run(&app, move |a| a.delete_removed(&id)).await
}
#[tauri::command]
pub async fn list_backups(app: S<'_>) -> Result<Vec<Backup>> {
    run(&app, |a| a.backups()).await
}
#[tauri::command]
pub async fn make_backup(app: S<'_>) -> Result<()> {
    run(&app, |a| a.with(|s| s.back_up().map(drop))).await
}
#[tauri::command]
pub async fn restore_backup(app: S<'_>, id: String) -> Result<()> {
    run(&app, move |a| {
        a.restore_backup(&id)
    })
    .await
}

// -------------------------------------------------------------------- exchange

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    id: String,
    report: refi::Report,
}
#[tauri::command]
pub async fn import_project(app: S<'_>, path: String, job: String, events: Channel<Progress>) -> Result<Opened> {
    let path = app.chosen(&path)?;
    long(&app, job, events, move |a, j| {
        let (id, report) = a.import_project(&path, j)?;
        a.open_project(&id)?;
        Ok(Opened { id, report })
    })
    .await
}
#[tauri::command]
pub async fn export_project(app: S<'_>, path: String, job: String, events: Channel<Progress>) -> Result<refi::Report> {
    let path = app.chosen(&path)?;
    long(&app, job, events, move |a, j| a.export_project(&path, j)).await
}
#[tauri::command]
pub async fn export_everything(app: S<'_>, path: String, job: String, events: Channel<Progress>) -> Result<usize> {
    let path = app.chosen(&path)?;
    long(&app, job, events, move |a, j| a.export_everything(&path, j)).await
}
#[tauri::command]
pub async fn export_codebook(app: S<'_>, path: String) -> Result<()> {
    let path = app.chosen(&path)?;
    run(&app, move |a| {
        let xml = a.with(|s| Ok(refi::codebook_xml(&rows::load(&s.db, false)?)))?;
        Ok(std::fs::write(path, xml)?)
    })
    .await
}
#[tauri::command]
pub async fn import_codebook(app: S<'_>, path: String) -> Result<usize> {
    let path = app.chosen(&path)?;
    run(&app, move |a| {
        let (codes, sets) = refi::read_codebook(&path)?;
        a.with(|s| {
            let what = format!("Imported a codebook with {}.", refi::count(codes.len(), "code", "codes"));
            s.noted("codebook import", |_| Ok(Some(journal::entry("code", what, vec![]))), |db| ops::merge_codebook(db, &codes, &sets), |_, _| {})
        })
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Merged {
    added: usize,
    notes: Vec<String>,
}
/// Adds the coding from a colleague's copy of this project.
#[tauri::command]
pub async fn merge_project(app: S<'_>, path: String) -> Result<Merged> {
    let path = app.chosen(&path)?;
    run(&app, move |a| {
        let tmp = a.dir.join(format!("merge-{}", new_id()));
        std::fs::create_dir_all(&tmp)?;
        let read = refi::read_project(&path, &tmp);
        let _ = std::fs::remove_dir_all(&tmp);
        let (other, _) = read?;
        a.with(|s| {
            let own = rows::load(&s.db, true)?;
            let (done, notes) = s.noted(
                "a colleague's coding",
                |_| Ok(Some(journal::entry("coding", "", vec![]))),
                |db| ops::merge_project(db, &other, &own),
                |(done, _), e| e.what = format!("Added {} from a colleague's copy.", refi::count(done.count, "coding", "codings")),
            )?;
            Ok(Merged { added: done.count, notes })
        })
    })
    .await
}

// -------------------------------------------------------------------- project

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceCard {
    #[serde(flatten)]
    source: Source,
    words: i64,
    /// Whether there is any text, and its revision.
    rev: Option<i64>,
    codings: i64,
    coders: Vec<String>,
    missing: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectView {
    id: String,
    project: Project,
    users: Vec<User>,
    sources: Vec<SourceCard>,
    codes: Vec<Code>,
    /// Quotes of each code.
    counts: BTreeMap<String, u64>,
    memos: Vec<Memo>,
    cases: Vec<Case>,
    case_links: Vec<CaseLink>,
    attributes: Vec<Attribute>,
    values: Vec<Value>,
    sets: Vec<Set>,
    findings: Vec<Finding>,
    evidence: Vec<Evidence>,
    diagrams: bool,
    history: HistoryState,
}

#[tauri::command]
pub async fn project_view(app: S<'_>) -> Result<ProjectView> {
    run(&app, |a| {
        a.with(|s| {
            let snap = s.snapshot()?;
            let w = &snap.whole;
            let texts: HashMap<String, (i64, i64)> = rows::all(&s.db, "SELECT source_id, rev, words FROM source_text", [], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?.into_iter().collect();
            let used: Vec<(String, Option<String>, i64)> = rows::all(
                &s.db,
                "SELECT s.source_id, c.user_id, COUNT(*) FROM codings c JOIN selections s ON s.id = c.selection_id GROUP BY 1, 2",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?;
            let files = s.files();
            let mut counts: BTreeMap<String, u64> = BTreeMap::new();
            for c in &w.codings {
                *counts.entry(c.code_id.clone()).or_default() += 1;
            }
            Ok(ProjectView {
                id: s.dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                project: w.project.clone(),
                users: w.users.clone(),
                sources: w
                    .sources
                    .iter()
                    .map(|x| SourceCard {
                        words: texts.get(&x.id).map_or(0, |t| t.1),
                        rev: texts.get(&x.id).map(|t| t.0),
                        codings: used.iter().filter(|u| u.0 == x.id).map(|u| u.2).sum(),
                        coders: used.iter().filter(|u| u.0 == x.id).filter_map(|u| u.1.clone()).collect(),
                        missing: x.kind != "text" && x.file.as_ref().is_none_or(|f| !files.join(f).is_file()),
                        source: x.clone(),
                    })
                    .collect(),
                codes: w.codes.clone(),
                counts,
                memos: w.memos.clone(),
                cases: w.cases.clone(),
                case_links: w.case_links.clone(),
                attributes: w.attributes.clone(),
                values: w.values.clone(),
                sets: w.sets.clone(),
                findings: w.findings.clone(),
                evidence: w.evidence.clone(),
                diagrams: w.graphs.is_some(),
                history: s.history(),
            })
        })
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceView {
    source: Source,
    text: Option<String>,
    rev: i64,
    pages: Vec<Page>,
    sync: Vec<Sync>,
    marks: Vec<Mark>,
    selections: Vec<Selection>,
    codings: Vec<Coding>,
}

#[tauri::command]
pub async fn source_view(app: S<'_>, id: String) -> Result<SourceView> {
    run(&app, move |a| {
        a.with(|s| {
            let body = rows::body(&s.db, &id, true)?;
            Ok(SourceView {
                source: rows::one_source(&s.db, &id)?,
                rev: rows::all(&s.db, "SELECT rev FROM source_text WHERE source_id = ?", [&id], |r| r.get(0))?.first().copied().unwrap_or(0),
                text: body.text,
                pages: body.pages,
                sync: body.sync,
                marks: body.marks,
                selections: rows::selections(&s.db, Some(&id))?,
                codings: rows::codings(&s.db, Some(&id))?,
            })
        })
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Changed {
    #[serde(flatten)]
    done: Done,
    label: String,
    history: HistoryState,
}

#[tauri::command]
pub async fn mutate(app: S<'_>, op: Op) -> Result<Changed> {
    run(&app, move |a| {
        a.with(|s| {
            let label = op.label();
            let done = s.mutate(op)?;
            Ok(Changed { done, label, history: s.history() })
        })
    })
    .await
}
#[tauri::command]
pub async fn undo(app: S<'_>) -> Result<Option<String>> {
    run(&app, |a| {
        a.with(|s| s.undo())
    })
    .await
}
#[tauri::command]
pub async fn redo(app: S<'_>) -> Result<Option<String>> {
    run(&app, |a| {
        a.with(|s| s.redo())
    })
    .await
}

// -------------------------------------------------------------------- sources

#[tauri::command]
pub async fn import_sources(app: S<'_>, paths: Vec<String>, job: String, events: Channel<Progress>) -> Result<Imported> {
    let paths = paths.iter().map(|p| app.chosen(p)).collect::<Result<Vec<_>>>()?;
    long(&app, job, events, move |a, j| a.import_files(&paths, j)).await
}
#[tauri::command]
pub async fn add_text(app: S<'_>, name: String, text: String) -> Result<String> {
    run(&app, move |a| a.add_text(&name, &text)).await
}
#[tauri::command]
pub async fn attach_transcript(app: S<'_>, id: String, path: String) -> Result<Vec<String>> {
    let path = app.chosen(&path)?;
    run(&app, move |a| a.attach_transcript(&id, &path)).await
}
#[tauri::command]
pub async fn relink(app: S<'_>, id: String, path: String, job: String, events: Channel<Progress>) -> Result<()> {
    let path = app.chosen(&path)?;
    long(&app, job, events, move |a, j| a.relink(&id, &path, j)).await
}

/// The waveform as bytes, empty when there is none.
#[tauri::command]
pub async fn peaks(app: S<'_>, id: String) -> Result<Response> {
    run(&app, move |a| {
        let path = a.with(|s| Ok(rows::one_source(&s.db, &id)?.file.map(|f| s.files().join(f))))?;
        Ok(Response::new(path.and_then(|p| std::fs::read(peaks_path(&p)).ok()).unwrap_or_default()))
    })
    .await
}

/// The player knows the length of recordings that could not be measured at import.
#[tauri::command]
pub async fn set_duration(app: S<'_>, id: String, ms: i64) -> Result<()> {
    run(&app, move |a| {
        a.with(|s| {
            s.db.execute("UPDATE sources SET duration_ms = ?2 WHERE id = ?1 AND duration_ms IS NULL", rusqlite::params![id, ms.max(0)])?;
            Ok(())
        })
    })
    .await
}

/// Page frames and the box of every character of the stored text, as little-endian numbers:
/// page count, then x y w h turn for each page, then left bottom right top for each character.
#[tauri::command]
pub async fn pdf_layout(app: S<'_>, id: String) -> Result<Response> {
    run(&app, move |a| {
        let (path, text) = a.with(|s| {
            let file = rows::one_source(&s.db, &id)?.file.ok_or_else(|| AppError::gone("PDF"))?;
            Ok((s.files().join(file), ops::text(&s.db, &id)?.unwrap_or_default()))
        })?;
        let t = a.pdf.read(&path)?;
        let map = align(&t.text, &text);
        let mut out: Vec<u8> = Vec::with_capacity(4 + t.frames.len() * 20 + map.len() * 16);
        out.extend((t.frames.len() as f32).to_le_bytes());
        for f in &t.frames {
            for v in [f.x, f.y, f.w, f.h, f32::from(f.turn)] {
                out.extend(v.to_le_bytes());
            }
        }
        for m in map {
            for v in m.map_or([0.0; 4], |i| t.boxes[i as usize]) {
                out.extend(v.to_le_bytes());
            }
        }
        Ok(Response::new(out))
    })
    .await
}

#[derive(Serialize)]
pub struct SpeakerCount {
    name: String,
    turns: usize,
}
#[tauri::command]
pub async fn speakers(app: S<'_>, id: String) -> Result<Vec<SpeakerCount>> {
    run(&app, move |a| {
        let text = a.with(|s| ops::text(&s.db, &id))?.unwrap_or_default();
        Ok(ops::speakers(&text).into_iter().map(|(name, turns)| SpeakerCount { name, turns }).collect())
    })
    .await
}

/// What a replacement of names would change, before it is done.
#[tauri::command]
pub async fn preview_names(app: S<'_>, swaps: Vec<Swap>, source_ids: Vec<String>, whole_word: bool, match_case: bool) -> Result<Found> {
    run(&app, move |a| {
        let snap = a.with(|s| s.snapshot())?;
        let mut out = Found::default();
        for id in &source_ids {
            let Some(d) = snap.docs.get(id) else { continue };
            for c in ops::swap_places(&d.text, &swaps, whole_word, match_case) {
                out.total += 1;
                if out.hits.len() < 500 {
                    out.hits.push(hit(id, d, c.from, c.to));
                }
            }
        }
        Ok(out)
    })
    .await
}

// -------------------------------------------------------------------- questions

#[tauri::command]
pub async fn retrieve(app: S<'_>, query: Query) -> Result<Vec<Quote>> {
    run(&app, move |a| ask(a, |c| c.retrieve(&query))).await
}
/// Quotes for selections that a memo or a case points at.
#[tauri::command]
pub async fn quotes_of(app: S<'_>, ids: Vec<String>) -> Result<Vec<Quote>> {
    run(&app, move |a| ask(a, |c| ids.iter().filter_map(|id| c.w.selections.iter().find(|s| s.id == *id)).map(|s| c.quote(s, &Filter::default())).collect())).await
}
#[tauri::command]
pub async fn matrix(app: S<'_>, query: MatrixQuery) -> Result<Matrix> {
    run(&app, move |a| ask(a, |c| c.matrix(&query))).await
}
#[tauri::command]
pub async fn together(app: S<'_>, codes: Vec<String>, subcodes: bool, filter: Filter) -> Result<Together> {
    run(&app, move |a| ask(a, |c| c.together(&codes, subcodes, &filter))).await
}
#[tauri::command]
pub async fn word_counts(app: S<'_>, query: WordQuery) -> Result<Words> {
    run(&app, move |a| ask(a, |c| c.words(&query))).await
}
#[tauri::command]
pub async fn find(app: S<'_>, query: FindQuery) -> Result<Found> {
    run(&app, move |a| ask(a, |c| c.find(&query))).await
}
#[tauri::command]
pub async fn compare(app: S<'_>, query: AgreementQuery) -> Result<Comparison> {
    run(&app, move |a| ask(a, |c| c.compare(&query))).await
}
#[tauri::command]
pub async fn save_report(app: S<'_>, wanted: Wanted, path: String) -> Result<()> {
    let path = app.chosen(&path)?;
    run(&app, move |a| a.save_report(&wanted, &path)).await
}
#[tauri::command]
pub async fn finding_cards(app: S<'_>) -> Result<Vec<FindingCard>> {
    run(&app, |a| ask(a, |c| c.finding_cards())).await
}
#[tauri::command]
pub async fn story(app: S<'_>, id: String) -> Result<Story> {
    run(&app, move |a| ask(a, |c| c.story(&id))?.ok_or_else(|| AppError::gone("finding"))).await
}
#[tauri::command]
pub async fn growth(app: S<'_>) -> Result<Vec<Growth>> {
    run(&app, |a| ask(a, |c| c.growth())).await
}
#[tauri::command]
pub async fn study_numbers(app: S<'_>) -> Result<Vec<(&'static str, String)>> {
    run(&app, |a| ask(a, numbers)).await
}
/// The record of decisions, of everything or of one item with what was merged into it.
#[tauri::command]
pub async fn journal(app: S<'_>, about: Option<String>) -> Result<Vec<Entry>> {
    run(&app, move |a| {
        ask(a, |c| {
            let Some(id) = about else { return c.w.journal.clone() };
            let ids = c.with_merged([id]);
            c.w.journal.iter().filter(|e| !e.undone && e.about.iter().any(|t| ids.contains(t))).cloned().collect()
        })
    })
    .await
}
/// Why something was decided. Kept with the entry, whatever is undone later.
#[tauri::command]
pub async fn give_reason(app: S<'_>, seq: i64, reason: String) -> Result<()> {
    run(&app, move |a| {
        a.with(|s| s.give_reason(seq, reason.trim()))
    })
    .await
}
#[tauri::command]
pub async fn check_draft(app: S<'_>, path: Option<String>, text: Option<String>, job: String, events: Channel<Progress>) -> Result<Arc<Checked>> {
    let path = path.map(|p| app.chosen(&p)).transpose()?;
    long(&app, job, events, move |a, j| {
        let (name, text) = match &path {
            Some(p) => (p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), import::manuscript(p)?),
            None => ("Pasted text".into(), text.unwrap_or_default()),
        };
        a.check_draft(&name, &text, j)
    })
    .await
}
/// The exact words at some places, to paste into a manuscript.
#[tauri::command]
pub async fn right_words(app: S<'_>, places: Vec<Selection>) -> Result<String> {
    run(&app, move |a| ask(a, |c| draft::right_words(c, &places))).await
}
#[tauri::command]
pub async fn save_pack(app: S<'_>, options: PackOptions, path: String) -> Result<()> {
    let path = app.chosen(&path)?;
    run(&app, move |a| a.save_pack(&options, &path)).await
}
#[tauri::command]
pub fn count_words(text: String) -> i64 {
    words(&text)
}

// -------------------------------------------------------------------- suggestions

fn slot(provider: &str) -> Result<&str> {
    if matches!(provider, "openai" | "anthropic") { Ok(provider) } else { Err(AppError::invalid("This service needs no key.")) }
}
#[tauri::command]
pub async fn set_key(app: S<'_>, provider: String, key: String) -> Result<()> {
    run(&app, move |a| a.vault.set(slot(&provider)?, key.trim())).await
}
#[tauri::command]
pub async fn has_key(app: S<'_>, provider: String) -> Result<bool> {
    run(&app, move |a| Ok(a.vault.get(slot(&provider)?)?.is_some())).await
}
#[tauri::command]
pub async fn ollama_models(app: S<'_>) -> Result<Vec<String>> {
    app.ollama_models().await
}
#[tauri::command]
pub async fn suggest(app: S<'_>, ask: Ask, job: String, events: Channel<Progress>) -> Result<Suggested> {
    let j = app.job(&job, move |p| {
        let _ = events.send(p);
    });
    let out = app.suggest(&ask, &j).await;
    app.job_done(&job);
    out
}

pub fn handler() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + std::marker::Sync + 'static {
    tauri::generate_handler![
        app_info, save_settings, open_page, show_data_folder, show_file, check_update, install_update,
        pick_files, pick_save, cancel, library, create_project, create_sample, open_project, close_project, remove_project,
        restore_project, delete_removed, list_backups, make_backup, restore_backup, import_project, export_project,
        export_everything, export_codebook, import_codebook, merge_project, project_view, source_view, mutate, undo, redo,
        finding_cards, story, growth, study_numbers, journal, give_reason, check_draft, right_words, save_pack,
        import_sources, add_text, attach_transcript, relink, peaks, set_duration, pdf_layout, speakers, preview_names, retrieve,
        quotes_of, matrix, together, word_counts, find, compare, save_report, count_words, set_key, has_key, ollama_models, suggest
    ]
}
