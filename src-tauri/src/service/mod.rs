// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! The running app: its folders, the open project and long jobs.
pub mod assist;
pub mod import;
pub mod library;
pub mod pack;
pub mod report;
pub mod sample;
pub mod settings;
pub mod vault;

use crate::core::readers::pdf::Pdf;
use crate::core::analysis::Ctx;
use crate::core::draft::{self, Checked};
use crate::db::Store;
use crate::error::{AppError, Result};
use serde::Serialize;
use settings::Settings;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use vault::Vault;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    /// 0 to 1, or nothing when the length is not known.
    pub at: Option<f32>,
    pub what: String,
}

/// Reports progress and tells whether to go on.
#[derive(Clone)]
pub struct Job {
    stop: Arc<AtomicBool>,
    tell: Arc<dyn Fn(Progress) + Send + Sync>,
}
impl Job {
    pub fn new(tell: impl Fn(Progress) + Send + Sync + 'static) -> Self {
        Self { stop: Arc::default(), tell: Arc::new(tell) }
    }
    pub fn silent() -> Self {
        Self::new(|_| {})
    }
    pub fn tell(&self, at: Option<f32>, what: &str) {
        (self.tell)(Progress { at, what: what.into() });
    }
    pub fn going(&self) -> bool {
        !self.stop.load(Ordering::Relaxed)
    }
    pub fn check(&self) -> Result<()> {
        if self.going() { Ok(()) } else { Err(AppError::cancelled()) }
    }
}

pub struct App {
    pub dir: PathBuf,
    pub vault: Vault,
    pub pdf: Pdf,
    settings: Mutex<Settings>,
    open: Mutex<Option<Store>>,
    jobs: Mutex<HashMap<String, Job>>,
    /// Files the user chose in a dialog or dropped on the window. Nothing else is read or written.
    chosen: Mutex<HashSet<PathBuf>>,
    /// The manuscript that was checked last, for its report. Never stored.
    draft: Mutex<Option<Arc<Checked>>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl App {
    pub fn start(dir: PathBuf, pdfium: PathBuf, usual: bool) -> Result<Self> {
        std::fs::create_dir_all(dir.join("projects"))?;
        let vault = Vault::new(if usual { "Themeloom" } else { "Themeloom (custom folder)" });
        let app = Self {
            settings: Mutex::new(settings::read(&dir)?),
            pdf: Pdf::start(pdfium),
            vault,
            open: Mutex::default(),
            jobs: Mutex::default(),
            chosen: Mutex::default(),
            draft: Mutex::default(),
            dir,
        };
        Ok(app)
    }

    // ------------------------------------------------------------ settings

    pub fn settings(&self) -> Settings {
        lock(&self.settings).clone()
    }
    pub fn change_settings(&self, f: impl FnOnce(&mut Settings)) -> Result<Settings> {
        let mut s = lock(&self.settings);
        let mut new = s.clone();
        f(&mut new);
        if new != *s {
            settings::write(&self.dir, &new)?;
            *s = new;
        }
        Ok(s.clone())
    }

    // ------------------------------------------------------------ project

    pub fn hold(&self) -> MutexGuard<'_, Option<Store>> {
        lock(&self.open)
    }
    pub fn with<T>(&self, f: impl FnOnce(&mut Store) -> Result<T>) -> Result<T> {
        let mut open = self.hold();
        let store = open.as_mut().ok_or_else(|| AppError::invalid("No project is open.").hint("Open or create a project first."))?;
        f(store)
    }

    /// Compares every quotation in a manuscript with the texts of the open project.
    pub fn check_draft(&self, name: &str, text: &str, job: &Job) -> Result<Arc<Checked>> {
        let snap = self.with(|s| s.snapshot())?;
        let text = crate::core::anchor::Normalised::new(text).text;
        let out = draft::check(&Ctx::new(&snap.whole, &snap.docs), name, &text, |at| {
            job.tell(Some(at), "Checking quotations");
            job.going()
        })
        .ok_or_else(AppError::cancelled)?;
        let out = Arc::new(out);
        *lock(&self.draft) = Some(out.clone());
        Ok(out)
    }
    pub fn last_draft(&self) -> Option<Arc<Checked>> {
        lock(&self.draft).clone()
    }
    pub fn forget_draft(&self) {
        *lock(&self.draft) = None;
    }

    // ------------------------------------------------------------ jobs and files

    pub fn job(&self, id: &str, tell: impl Fn(Progress) + Send + Sync + 'static) -> Job {
        let j = Job::new(tell);
        lock(&self.jobs).insert(id.into(), j.clone());
        j
    }
    pub fn job_done(&self, id: &str) {
        lock(&self.jobs).remove(id);
    }
    pub fn cancel(&self, id: &str) {
        if let Some(j) = lock(&self.jobs).get(id) {
            j.stop.store(true, Ordering::Relaxed);
        }
    }

    pub fn choose(&self, p: &Path) {
        lock(&self.chosen).insert(p.to_path_buf());
    }
    pub fn chosen(&self, p: &str) -> Result<PathBuf> {
        let p = PathBuf::from(p);
        if lock(&self.chosen).contains(&p) {
            Ok(p)
        } else {
            Err(AppError::invalid("That file was not chosen in this window.").hint("Choose it again with the file dialog."))
        }
    }
}

/// A file name without characters Windows refuses.
pub fn safe_name(s: &str) -> String {
    let t: String = s.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '-' } else { c }).collect();
    let t: String = t.trim().trim_end_matches('.').chars().take(90).collect();
    if t.is_empty() { "Untitled".into() } else { t }
}
