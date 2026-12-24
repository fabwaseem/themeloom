// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Code that depends on the operating system, behind one trait. macOS draws its own
//! window buttons and reloads a crashed page through Tauri, and Linux needs neither hook.
#[cfg(windows)]
mod windows;

/// What the custom title bar needs from the system.
pub trait WindowChrome {
    /// Connects the drawn maximise button to the system's own window features.
    fn attach(window: &tauri::WebviewWindow);
    /// Loads the page again when the browser engine behind it has crashed.
    fn revive(window: &tauri::WebviewWindow);
}

#[cfg(windows)]
pub use windows::Windows as Platform;

#[cfg(not(windows))]
pub struct Platform;
#[cfg(not(windows))]
impl WindowChrome for Platform {
    fn attach(_: &tauri::WebviewWindow) {}
    fn revive(_: &tauri::WebviewWindow) {}
}
