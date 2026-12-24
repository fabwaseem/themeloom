// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! PDF text with the place of every character. PDFium is not safe to use from several
//! threads, so one thread owns it and answers requests in turn.
use crate::core::model::Page;
use crate::error::{AppError, Result};
use pdfium_render::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};

/// One character's box in page points from the bottom left: left, bottom, right, top.
pub type Box4 = [f32; 4];

#[derive(Debug, Clone, Default)]
pub struct PdfText {
    pub text: String,
    pub pages: Vec<Page>,
    /// One entry for each character of `text`. Joined line breaks have an empty box.
    pub boxes: Vec<Box4>,
    pub frames: Vec<Frame>,
}

/// How page points relate to the picture of the page.
#[derive(Debug, Clone, Copy, Default, serde::Serialize)]
pub struct Frame {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Quarter turns clockwise.
    pub turn: u8,
}

type Job = Box<dyn FnOnce(&mut Worker) + Send>;

struct Worker {
    pdfium: std::result::Result<&'static Pdfium, String>,
    /// The last document used, because pages are asked for one after another.
    last: Option<(PathBuf, PdfDocument<'static>)>,
}

#[derive(Clone)]
pub struct Pdf(Sender<Job>);

/// PDFium's file, fetched by `tools/pdfium.mjs`.
pub const LIBRARY: &str = if cfg!(windows) {
    "pdfium.dll"
} else if cfg!(target_os = "macos") {
    "libpdfium.dylib"
} else {
    "libpdfium.so"
};

fn refuse(e: PdfiumError) -> AppError {
    match e {
        PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError) => {
            AppError::format("This PDF is protected with a password.").hint("Open it in a PDF program, save a copy without the password, and import the copy.")
        }
        e => AppError::format("This PDF is damaged or uses a format that cannot be read.").hint("Open it in a PDF program and save or print it to a new PDF.").detail(format!("{e:?}")),
    }
}

impl Worker {
    fn open(&mut self, path: &Path) -> Result<&PdfDocument<'static>> {
        if self.last.as_ref().is_none_or(|l| l.0 != path) {
            let p = self.pdfium.clone().map_err(|e| {
                AppError::format(format!("The PDF reader ({LIBRARY}) could not be started.")).hint("Reinstall Themeloom to restore the missing file.").detail(e)
            })?;
            // Read fully, so the file on disk is not held open.
            let doc = p.load_pdf_from_byte_vec(std::fs::read(path)?, None).map_err(refuse)?;
            self.last = Some((path.into(), doc));
        }
        self.last.as_ref().map(|l| &l.1).ok_or_else(|| AppError::gone("document"))
    }
}

impl Pdf {
    pub fn start(library: PathBuf) -> Self {
        let (tx, rx) = channel::<Job>();
        let run = move || {
            let pdfium = Pdfium::bind_to_library(&library).map(|b| &*Box::leak(Box::new(Pdfium::new(b)))).map_err(|e| format!("{e:?}"));
            let mut w = Worker { pdfium, last: None };
            while let Ok(job) = rx.recv() {
                // One strange page must not end the reader for the whole session.
                if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(&mut w))).is_err() {
                    w.last = None;
                }
            }
        };
        if let Err(e) = std::thread::Builder::new().name("pdfium".into()).stack_size(16 << 20).spawn(run) {
            tracing::error!("pdf thread: {e}");
        }
        Self(tx)
    }

    fn ask<T: Send + 'static>(&self, f: impl FnOnce(&mut Worker) -> Result<T> + Send + 'static) -> Result<T> {
        let (tx, rx) = channel();
        let gone = || AppError::format("This PDF could not be read.").hint("Open it in a PDF program and save it as a new PDF.");
        self.0.send(Box::new(move |w| drop(tx.send(f(w))))).map_err(|_| gone())?;
        rx.recv().map_err(|_| gone())?
    }

    pub fn read(&self, path: &Path) -> Result<PdfText> {
        let path = path.to_path_buf();
        self.ask(move |w| extract(w.open(&path)?))
    }

    /// The page as PNG, `width` pixels wide.
    pub fn picture(&self, path: &Path, page: usize, width: u32) -> Result<Vec<u8>> {
        let path = path.to_path_buf();
        let (w, h, rgba) = self.ask(move |k| {
            let doc = k.open(&path)?;
            let p = doc.pages().get(page as PdfPageIndex).map_err(refuse)?;
            let ratio = p.height().value / p.width().value.max(1.0);
            let w = width.clamp(40, 4000) as i32;
            let h = ((w as f32 * ratio).round() as i32).clamp(1, 12_000);
            let cfg = PdfRenderConfig::new().set_fixed_size(w, h).set_clear_color(PdfColor::WHITE).clear_before_rendering(true).render_annotations(true);
            let bmp = p.render_with_config(&cfg).map_err(refuse)?;
            Ok((bmp.width() as u32, bmp.height() as u32, bmp.as_rgba_bytes()))
        })?;
        crate::core::media::png(w, h, &rgba)
    }

    /// Lets go of a document before its file is moved or removed.
    pub fn forget(&self) {
        let _ = self.0.send(Box::new(|w| w.last = None));
    }
}

struct Glyph {
    c: char,
    b: Box4,
}

fn extract(doc: &PdfDocument) -> Result<PdfText> {
    let mut out = PdfText::default();
    let mut at = 0i64;
    for (n, page) in doc.pages().iter().enumerate() {
        let (w, h) = (page.width().value, page.height().value);
        let turn = match page.rotation() {
            Ok(PdfPageRenderRotation::Degrees90) => 1,
            Ok(PdfPageRenderRotation::Degrees180) => 2,
            Ok(PdfPageRenderRotation::Degrees270) => 3,
            _ => 0,
        };
        let b = page.boundaries().bounding().map(|b| b.bounds).ok();
        let (x, y) = b.map_or((0.0, 0.0), |b| (b.left().value, b.bottom().value));
        out.frames.push(Frame { x, y, w, h, turn });
        let mut glyphs = vec![];
        if let Ok(t) = page.text() {
            for c in t.chars().iter() {
                let Some(ch) = c.unicode_char() else { continue };
                let b = c.loose_bounds().or_else(|_| c.tight_bounds()).map(|r| [r.left().value, r.bottom().value, r.right().value, r.top().value]).unwrap_or([0.0; 4]);
                glyphs.push(Glyph { c: ch, b });
            }
        }
        if n > 0 {
            out.text.push('\n');
            out.boxes.push([0.0; 4]);
            at += 1;
        }
        let start = at;
        for (c, b) in flow(&glyphs) {
            out.text.push(c);
            out.boxes.push(b);
            at += 1;
        }
        out.pages.push(Page { page: n as i64 + 1, start, end: at, w: f64::from(w), h: f64::from(h) });
    }
    Ok(out)
}

/// Joins the lines of a paragraph, so that text reads and is quoted as sentences.
fn flow(glyphs: &[Glyph]) -> Vec<(char, Box4)> {
    let mut lines: Vec<Vec<&Glyph>> = vec![vec![]];
    for g in glyphs {
        match g.c {
            '\n' => lines.push(vec![]),
            '\r' | '\0' | '\u{feff}' => {}
            _ => {
                if let Some(l) = lines.last_mut() {
                    l.push(g);
                }
            }
        }
    }
    lines.retain(|l| l.iter().any(|g| !g.c.is_whitespace()));
    let real = |l: &[&Glyph]| {
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for g in l.iter().filter(|g| g.b[2] > g.b[0]) {
            b = [b[0].min(g.b[0]), b[1].min(g.b[1]), b[2].max(g.b[2]), b[3].max(g.b[3])];
        }
        b
    };
    let sizes: Vec<Box4> = lines.iter().map(|l| real(l)).collect();
    let mut out: Vec<(char, Box4)> = vec![];
    for (i, l) in lines.iter().enumerate() {
        for g in l {
            // PDFium marks a hyphen at a line end with U+0002.
            out.push((if g.c == '\u{2}' { '-' } else { g.c }, g.b));
        }
        let Some(next) = sizes.get(i + 1) else { break };
        let this = sizes[i];
        let height = (this[3] - this[1]).max(1.0);
        let gap = this[1] - next[3];
        // The widest line near this one shows where the column ends.
        let near = &sizes[i.saturating_sub(4)..(i + 5).min(sizes.len())];
        let edge = near.iter().filter(|s| (s[0] - this[0]).abs() < height * 3.0).map(|s| s[2]).fold(this[2], f32::max);
        let full = this[2] > edge - (edge - this[0]) * 0.14;
        let close = gap < height * 0.75 && gap > -height * 1.5 && (next[0] - this[0]).abs() < height * 3.0;
        let same_size = ((next[3] - next[1]) - height).abs() < height * 0.45;
        if full && close && same_size {
            if matches!(l.last().map(|g| g.c), Some('\u{2}')) {
                out.pop();
            } else if out.last().is_some_and(|x| !x.0.is_whitespace()) {
                out.push((' ', [0.0; 4]));
            }
        } else {
            while out.last().is_some_and(|x| x.0 == ' ') {
                out.pop();
            }
            out.push(('\n', [0.0; 4]));
        }
    }
    out
}

/// For each character of `have`, the index of the same character in `from`. Spaces are
/// ignored, so text extracted by another program, or edited since, still finds its place.
pub fn align(from: &str, have: &str) -> Vec<Option<u32>> {
    let solid = |s: &str| s.chars().enumerate().filter(|(_, c)| !c.is_whitespace()).map(|(i, c)| (i as u32, c)).collect::<Vec<_>>();
    let (a, b) = (solid(from), solid(have));
    let mut out = vec![None; have.chars().count()];
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if a[i].1 == b[j].1 {
            out[b[j].0 as usize] = Some(a[i].0);
            i += 1;
            j += 1;
            continue;
        }
        // Find the nearest place where ten characters agree again.
        let same = |i: usize, j: usize| (0..10).all(|k| matches!((a.get(i + k), b.get(j + k)), (Some(x), Some(y)) if x.1 == y.1) || (a.len() - i <= k && b.len() - j <= k));
        let found = (1..4000usize).find_map(|d| {
            let steps = if d < 300 { (0..=d).collect::<Vec<_>>() } else { vec![0, d] };
            steps.into_iter().find(|&x| i + x < a.len() && j + (d - x) < b.len() && same(i + x, j + d - x)).map(|x| (i + x, j + d - x))
        });
        match found {
            Some(f) => (i, j) = f,
            None => break,
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alignment_survives_other_spacing_and_edits() {
        let a = "The café closed at noon, and nobody minded very much at all.";
        assert!(align(a, a).iter().enumerate().all(|(i, x)| x.is_none_or(|x| x as usize == i)));
        let b = "The  café\nclosed at nine o'clock, and nobody minded very\n\nmuch at all.";
        let m = align(a, b);
        let (ac, bc): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
        let hits = m.iter().enumerate().filter_map(|(j, i)| i.map(|i| (ac[i as usize], bc[j]))).collect::<Vec<_>>();
        assert!(hits.iter().all(|(x, y)| x == y));
        assert!(hits.len() > 40);
        assert_eq!(m[b.chars().count() - 1], Some(a.chars().count() as u32 - 1));
        assert!(align("", "abc").iter().all(Option::is_none));
    }
}
