// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Errors reach the user as they are, so each one is a plain sentence with a next step.
use serde::{Serialize, Serializer, ser::SerializeStruct};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Data,
    Invalid,
    NotFound,
    File,
    Format,
    Cancelled,
    Network,
    Vault,
}

#[derive(Debug, Clone, thiserror::Error)]
#[error("{message}")]
pub struct AppError {
    pub kind: Kind,
    pub message: String,
    pub hint: Option<String>,
    pub detail: Option<String>,
}

pub type Result<T> = std::result::Result<T, AppError>;

impl AppError {
    pub fn new(kind: Kind, message: impl Into<String>) -> Self {
        Self { kind, message: message.into(), hint: None, detail: None }
    }
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(Kind::Invalid, message)
    }
    pub fn format(message: impl Into<String>) -> Self {
        Self::new(Kind::Format, message)
    }
    pub fn gone(what: &str) -> Self {
        Self::new(Kind::NotFound, format!("That {what} no longer exists.")).hint("It may have been removed. Reload with F5.")
    }
    pub fn cancelled() -> Self {
        Self::new(Kind::Cancelled, "Cancelled. Nothing was changed.")
    }
    pub fn hint(mut self, h: impl Into<String>) -> Self {
        self.hint = Some(h.into());
        self
    }
    pub fn detail(mut self, d: impl std::fmt::Display) -> Self {
        self.detail = Some(d.to_string());
        self
    }
    fn code(&self) -> &'static str {
        match self.kind {
            Kind::Data => "data",
            Kind::Invalid => "invalid",
            Kind::NotFound => "notFound",
            Kind::File => "file",
            Kind::Format => "format",
            Kind::Cancelled => "cancelled",
            Kind::Network => "network",
            Kind::Vault => "vault",
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        let mut st = s.serialize_struct("AppError", 4)?;
        st.serialize_field("code", self.code())?;
        st.serialize_field("message", &self.message)?;
        st.serialize_field("hint", &self.hint)?;
        st.serialize_field("detail", &self.detail)?;
        st.end()
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        Self::new(Kind::Data, "The project file could not be read or saved.")
            .hint("Check that the disk is not full, then try again. Your last saved change is safe.")
            .detail(e)
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        let message = match e.kind() {
            std::io::ErrorKind::NotFound => "The file could not be found.",
            std::io::ErrorKind::PermissionDenied => "The system did not allow access to the file.",
            std::io::ErrorKind::StorageFull => "The disk is full.",
            _ => "The file could not be read or saved.",
        };
        Self::new(Kind::File, message)
            .hint("Check that the file is not open in another program and that you may use that folder.")
            .detail(e)
    }
}

impl From<zip::result::ZipError> for AppError {
    fn from(e: zip::result::ZipError) -> Self {
        Self::format("The file is damaged or is not a valid package.").hint("Export or download it again.").detail(e)
    }
}

impl From<tauri::Error> for AppError {
    fn from(e: tauri::Error) -> Self {
        Self::new(Kind::Data, "Something went wrong inside Themeloom.").hint("Restart the app and try again.").detail(e)
    }
}
