// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
pub mod commands;
pub mod core;
pub mod db;
pub mod error;
pub mod platform;
pub mod protocol;
pub mod service;
pub mod update;

use crate::core::readers::pdf;
use platform::{Platform, WindowChrome};
use service::App;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{DragDropEvent, Manager, WindowEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
use tauri_plugin_window_state::StateFlags;

/// Another data folder, used by tests and by people who keep their projects elsewhere.
fn other_dir() -> Option<PathBuf> {
    std::env::var_os("THEMELOOM_DATA_DIR").filter(|d| !d.is_empty()).and_then(|d| std::path::absolute(d).ok())
}

/// The window's place is kept beside the other data. The plugin joins this to the usual
/// folder, and an absolute path replaces it.
fn window_file() -> String {
    other_dir().map_or_else(|| ".window-state.json".into(), |d| d.join("window-state.json").to_string_lossy().into_owned())
}

fn pdfium(app: &tauri::App) -> PathBuf {
    let packed = app.path().resource_dir().map(|d| d.join("pdfium").join(pdf::LIBRARY)).unwrap_or_default();
    if cfg!(debug_assertions) && !packed.is_file() {
        return PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/pdfium").join(pdf::LIBRARY);
    }
    packed
}

pub fn run() {
    tracing_subscriber::fmt().with_max_level(tracing::Level::WARN).with_writer(std::io::stderr).init();
    let app = tauri::Builder::default();
    // On macOS the page is loaded again when the web engine behind it has crashed.
    #[cfg(target_os = "macos")]
    let app = app.on_web_content_process_terminate(|w| {
        let _ = w.reload();
    });
    let built = app
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_filename(window_file())
                .with_state_flags(StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED)
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::Builder::new().open_js_links_on_click(false).build())
        .register_asynchronous_uri_scheme_protocol("loom", |ctx, req, out| {
            let app = ctx.app_handle().state::<Arc<App>>().inner().clone();
            tauri::async_runtime::spawn_blocking(move || out.respond(protocol::answer(&app, &req)));
        })
        .on_window_event(|w, e| {
            // Files dropped on the window count as chosen by the user.
            if let WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) = e
                && let Some(app) = w.try_state::<Arc<App>>()
            {
                paths.iter().for_each(|p| app.choose(p));
            }
            if let WindowEvent::Destroyed = e
                && let Some(app) = w.try_state::<Arc<App>>()
            {
                let _ = app.close_project();
            }
        })
        .setup(|app| {
            if update::ENABLED {
                app.handle().plugin(tauri_plugin_updater::Builder::new().pubkey(update::PUBLIC_KEY).build())?;
            }
            let other = other_dir();
            let usual = other.is_none();
            let dir = match other {
                Some(d) => d,
                None => app.path().app_data_dir()?,
            };
            match App::start(dir.clone(), pdfium(app), usual) {
                Ok(state) => {
                    app.manage(Arc::new(state));
                }
                Err(e) => {
                    // The window is useless without its data, so say why and stop.
                    app.dialog()
                        .message(format!("{}\n\nFolder: {}\n{}", e.message, dir.display(), e.detail.unwrap_or_default()))
                        .title("Themeloom cannot start")
                        .kind(MessageDialogKind::Error)
                        .blocking_show();
                    std::process::exit(1);
                }
            }
            if let Some(w) = app.get_webview_window("main") {
                Platform::attach(&w);
                Platform::revive(&w);
            }
            Ok(())
        })
        .invoke_handler(commands::handler())
        .run(tauri::generate_context!());
    if let Err(e) = built {
        tracing::error!("Themeloom stopped: {e}");
        std::process::exit(1);
    }
}
