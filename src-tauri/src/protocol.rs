// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! `loom://` serves the open project's own files to the window: recordings with seeking,
//! pictures and drawn PDF pages. Ids are looked up, never used as paths.
use crate::db::rows;
use crate::error::{AppError, Result};
use crate::service::App;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use tauri::http::{Request, Response, StatusCode, header};

/// Largest piece sent at once. The player asks for the next one by itself.
const PIECE: u64 = 4 << 20;

fn file_of(app: &App, id: &str) -> Result<PathBuf> {
    app.with(|s| {
        let src = rows::one_source(&s.db, id)?;
        let name = src.file.ok_or_else(|| AppError::gone("file"))?;
        let path = s.files().join(&name);
        // Names are made by the app. This only guards against an edited project file.
        if name.contains(['/', '\\', ':']) || !path.is_file() { Err(AppError::gone("file")) } else { Ok(path) }
    })
}

fn mime(p: &std::path::Path) -> &'static str {
    match p.extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "wav" => "audio/wav",
        "ogg" | "oga" | "opus" => "audio/ogg",
        "flac" => "audio/flac",
        "aac" => "audio/aac",
        "mp4" | "m4v" | "mov" => "video/mp4",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "ogv" => "video/ogg",
        _ => "application/octet-stream",
    }
}

/// `bytes=a-b`, `bytes=a-` or `bytes=-n` as first and last byte.
fn range(h: &str, len: u64) -> Option<(u64, u64)> {
    let (a, b) = h.trim().strip_prefix("bytes=")?.split(',').next()?.split_once('-')?;
    let (from, to) = match (a.trim().parse::<u64>().ok(), b.trim().parse::<u64>().ok()) {
        (Some(a), Some(b)) => (a, b.min(len.saturating_sub(1))),
        (Some(a), None) => (a, len.saturating_sub(1)),
        (None, Some(n)) => (len.saturating_sub(n), len.saturating_sub(1)),
        _ => return None,
    };
    (from <= to && from < len).then_some((from, to))
}

fn serve(app: &App, req: &Request<Vec<u8>>) -> Result<Response<Vec<u8>>> {
    let parts: Vec<&str> = req.uri().path().trim_matches('/').split('/').collect();
    let base = Response::builder().header(header::X_CONTENT_TYPE_OPTIONS, "nosniff");
    // Linux reads recordings with `fetch`, which needs the page's own address named here.
    let base = if cfg!(target_os = "linux") { base.header(header::ACCESS_CONTROL_ALLOW_ORIGIN, if tauri::is_dev() { "http://localhost:1441" } else { "tauri://localhost" }) } else { base };
    let done = |r: std::result::Result<Response<Vec<u8>>, tauri::http::Error>| r.map_err(|e| AppError::invalid("This address is not valid.").detail(e));
    match parts[..] {
        ["file", id] => {
            let path = file_of(app, id)?;
            let mut f = std::fs::File::open(&path)?;
            let len = f.metadata()?.len();
            let base = base.header(header::CONTENT_TYPE, mime(&path)).header(header::ACCEPT_RANGES, "bytes");
            let asked = req.headers().get(header::RANGE).and_then(|h| h.to_str().ok());
            let Some(h) = asked else {
                let mut b = Vec::with_capacity(len as usize);
                f.read_to_end(&mut b)?;
                return done(base.body(b));
            };
            let Some((from, to)) = range(h, len) else {
                return done(base.status(StatusCode::RANGE_NOT_SATISFIABLE).header(header::CONTENT_RANGE, format!("bytes */{len}")).body(vec![]));
            };
            let to = to.min(from + PIECE - 1);
            f.seek(SeekFrom::Start(from))?;
            let mut b = Vec::with_capacity((to - from + 1) as usize);
            f.take(to - from + 1).read_to_end(&mut b)?;
            done(base.status(StatusCode::PARTIAL_CONTENT).header(header::CONTENT_RANGE, format!("bytes {from}-{to}/{len}")).body(b))
        }
        ["page", id, n] => {
            let n: usize = n.parse().map_err(|_| AppError::gone("page"))?;
            let width = req.uri().query().and_then(|q| q.strip_prefix("w=")).and_then(|w| w.parse().ok()).unwrap_or(900);
            let png = app.pdf.picture(&file_of(app, id)?, n.max(1) - 1, width)?;
            done(base.header(header::CONTENT_TYPE, "image/png").header(header::CACHE_CONTROL, "private, max-age=3600").body(png))
        }
        _ => Err(AppError::gone("file")),
    }
}

pub fn answer(app: &App, req: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    serve(app, req).unwrap_or_else(|e| {
        let mut r = Response::new(e.message.into_bytes());
        *r.status_mut() = StatusCode::NOT_FOUND;
        r
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn ranges() {
        let r = |h| super::range(h, 100);
        assert_eq!(r("bytes=0-"), Some((0, 99)));
        assert_eq!(r("bytes=10-19"), Some((10, 19)));
        assert_eq!(r("bytes=90-500"), Some((90, 99)));
        assert_eq!(r("bytes=-5"), Some((95, 99)));
        assert_eq!((r("bytes=100-"), r("bytes=9-3"), r("x"), super::range("bytes=0-", 0)), (None, None, None, None));
    }
}
