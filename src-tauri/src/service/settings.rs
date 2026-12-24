// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Choices of the user, in one readable file. Keys and passwords are never in it.
use crate::error::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// system, light or dark
    pub theme: String,
    /// Reading size in pixels.
    pub text_size: f64,
    /// narrow, medium or wide
    pub column: String,
    /// Tint coded text, or show only the threads.
    pub tint: bool,
    pub line_numbers: bool,
    pub coder: String,
    pub stop_languages: Vec<String>,
    pub ignored_words: Vec<String>,
    pub assist: Assist,
    pub check_updates: bool,
    /// Kept by the app, not shown as a choice.
    pub last_project: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Assist {
    pub on: bool,
    /// ollama, openai or anthropic
    pub provider: String,
    pub ollama_model: String,
    pub openai_url: String,
    pub openai_model: String,
    pub anthropic_model: String,
    /// The user has read what is sent where, for the provider named here.
    pub agreed: String,
}

impl Default for Assist {
    fn default() -> Self {
        Self {
            on: false,
            provider: "ollama".into(),
            ollama_model: String::new(),
            openai_url: "https://api.openai.com/v1".into(),
            openai_model: String::new(),
            anthropic_model: "claude-opus-5-6".into(),
            agreed: String::new(),
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "system".into(),
            text_size: 17.0,
            column: "medium".into(),
            tint: true,
            line_numbers: true,
            coder: String::new(),
            stop_languages: vec!["en".into()],
            ignored_words: vec![],
            assist: Assist::default(),
            check_updates: true,
            last_project: None,
        }
    }
}

pub fn read(dir: &Path) -> Result<Settings> {
    let path = dir.join("settings.json");
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Settings::default()),
        Err(e) => return Err(e.into()),
    };
    Ok(serde_json::from_str(&text).unwrap_or_else(|e| {
        // A damaged settings file must not keep anyone from their projects.
        tracing::warn!("settings were reset: {e}");
        let _ = std::fs::rename(&path, dir.join("settings.damaged.json"));
        Settings::default()
    }))
}

/// Written beside the old file first, so a power cut leaves one of the two whole.
pub fn write(dir: &Path, s: &Settings) -> Result<()> {
    let text = serde_json::to_string_pretty(s).map_err(std::io::Error::other)?;
    let tmp = dir.join("settings.json.new");
    std::fs::write(&tmp, text)?;
    std::fs::rename(tmp, dir.join("settings.json"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_of_earlier_versions_still_open() {
        let old = r#"{ "theme": "dark", "lastProject": "p", "licence": "THEMELOOM.x.y", "started": 5, "seen": 9 }"#;
        let s: Settings = serde_json::from_str(old).unwrap();
        assert_eq!((s.theme.as_str(), s.last_project.as_deref()), ("dark", Some("p")));
        assert!(!serde_json::to_string(&s).unwrap().contains("licence"));
    }
}
