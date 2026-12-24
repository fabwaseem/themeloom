// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! The plain records of a project, shared by storage, exchange and analysis.
use super::anchor::CharIndex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}
pub fn now() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub description: String,
    pub created: String,
    pub modified: String,
    /// The coder whose name goes on new codings.
    pub user_id: String,
    pub sample: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct User {
    pub id: String,
    pub name: String,
    pub initials: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Source {
    pub id: String,
    /// text, pdf, image, audio or video
    pub kind: String,
    pub name: String,
    pub description: String,
    /// File name inside the project's `files` folder.
    pub file: Option<String>,
    pub original_name: Option<String>,
    pub created: String,
    pub modified: String,
    pub created_by: Option<String>,
    pub sort: f64,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub duration_ms: Option<i64>,
    pub pages: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Page {
    pub page: i64,
    pub start: i64,
    pub end: i64,
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Sync {
    pub id: String,
    pub pos: i64,
    pub ms: i64,
}

/// Bold, italic, underline or heading in the original document.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Mark {
    pub start: i64,
    pub end: i64,
    pub kind: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Code {
    pub id: String,
    pub parent_id: Option<String>,
    pub sort: f64,
    pub name: String,
    pub colour: String,
    pub definition: String,
    pub use_when: String,
    pub avoid_when: String,
    pub codable: bool,
    /// A digit from 1 to 9 that applies this code.
    pub key: Option<String>,
    pub created: String,
}

/// A marked part of a source. Text counts code points; regions use image pixels from the
/// top left, or PDF points from the bottom left; times are milliseconds. A selection with
/// none of these stands for the whole source.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Selection {
    pub id: String,
    pub source_id: String,
    pub start: Option<i64>,
    pub end: Option<i64>,
    pub page: Option<i64>,
    pub x1: Option<f64>,
    pub y1: Option<f64>,
    pub x2: Option<f64>,
    pub y2: Option<f64>,
    pub t1: Option<i64>,
    pub t2: Option<i64>,
    pub name: String,
    pub comment: String,
    pub created: String,
    pub created_by: Option<String>,
}

impl Selection {
    pub fn text(&self) -> Option<(usize, usize)> {
        match (self.start, self.end) {
            (Some(a), Some(b)) if a >= 0 && b >= a => Some((a as usize, b as usize)),
            _ => None,
        }
    }
    /// Page, left, top, right, bottom with the smaller number first on each axis.
    pub fn region(&self) -> Option<(i64, f64, f64, f64, f64)> {
        match (self.x1, self.y1, self.x2, self.y2) {
            (Some(a), Some(b), Some(c), Some(d)) => Some((self.page.unwrap_or(0), a.min(c), b.min(d), a.max(c), b.max(d))),
            _ => None,
        }
    }
    pub fn time(&self) -> Option<(i64, i64)> {
        Some((self.t1?, self.t2?))
    }
    pub fn is_whole(&self) -> bool {
        self.start.is_none() && self.x1.is_none() && self.t1.is_none()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Coding {
    pub id: String,
    pub selection_id: String,
    pub code_id: String,
    pub user_id: Option<String>,
    pub created: String,
    /// Chosen as a typical example of the code.
    pub example: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Memo {
    pub id: String,
    pub title: String,
    pub body: String,
    pub created: String,
    pub modified: String,
    pub created_by: Option<String>,
    pub links: Vec<Target>,
}

/// Anything a memo or a value can point at: project, source, selection, coding, code, case, set, memo.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Target {
    pub kind: String,
    pub id: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Case {
    pub id: String,
    pub name: String,
    pub description: String,
    pub sort: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CaseLink {
    pub id: String,
    pub case_id: String,
    pub source_id: String,
    pub selection_id: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Attribute {
    pub id: String,
    pub name: String,
    /// Text, Integer, Float, Boolean, Date or DateTime, as in REFI-QDA.
    #[serde(rename = "type")]
    pub kind: String,
    pub description: String,
    pub sort: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Value {
    pub attribute_id: String,
    /// case or source
    pub target_kind: String,
    pub target_id: String,
    pub value: String,
}

/// A theme (a set of codes) or a group of sources. Imported sets may hold both.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Set {
    pub id: String,
    pub name: String,
    pub description: String,
    /// theme or group
    pub kind: String,
    pub sort: f64,
    pub members: Vec<Target>,
}

/// A named relation between two items, kept from other programs.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Link {
    pub id: String,
    pub name: String,
    pub direction: String,
    pub colour: Option<String>,
    pub origin: String,
    pub target: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SourceBody {
    pub text: Option<String>,
    pub pages: Vec<Page>,
    pub sync: Vec<Sync>,
    pub marks: Vec<Mark>,
}

/// A claim the study makes, with the codes and themes it rests on.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Finding {
    pub id: String,
    pub claim: String,
    /// What the researcher makes of it.
    pub reading: String,
    pub sort: f64,
    pub created: String,
    pub modified: String,
    pub created_by: Option<String>,
    pub rests: Vec<Target>,
}

/// A passage weighed for a finding.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Evidence {
    pub id: String,
    pub finding_id: String,
    pub selection_id: String,
    /// for, against or aside
    pub stance: String,
    pub note: String,
    /// The words when the passage was weighed, to notice later edits.
    pub words: String,
    pub created: String,
    pub created_by: Option<String>,
}

/// One decision in the life of the project.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Entry {
    pub seq: i64,
    pub at: String,
    pub user: String,
    /// code, coding, theme, finding, text, source, case, memo or project
    pub kind: String,
    pub what: String,
    pub was: String,
    pub now: String,
    pub reason: String,
    pub undone: bool,
    pub about: Vec<String>,
}

/// A name that a coding had before it was merged, split or recoded.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Earlier {
    pub coding_id: String,
    pub at: String,
    pub user: String,
    pub was: String,
}

/// Everything in a project except the files themselves.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Whole {
    pub project: Project,
    pub users: Vec<User>,
    pub sources: Vec<Source>,
    pub bodies: HashMap<String, SourceBody>,
    pub codes: Vec<Code>,
    pub selections: Vec<Selection>,
    pub codings: Vec<Coding>,
    pub memos: Vec<Memo>,
    pub cases: Vec<Case>,
    pub case_links: Vec<CaseLink>,
    pub attributes: Vec<Attribute>,
    pub values: Vec<Value>,
    pub sets: Vec<Set>,
    pub links: Vec<Link>,
    pub findings: Vec<Finding>,
    pub evidence: Vec<Evidence>,
    pub journal: Vec<Entry>,
    pub earlier: Vec<Earlier>,
    /// The `<Graphs>` part of an imported file, kept word for word and written back.
    pub graphs: Option<String>,
}

/// A text with its index, shared between queries.
#[derive(Debug)]
pub struct Doc {
    pub text: String,
    pub idx: CharIndex,
}

impl Doc {
    pub fn new(text: String) -> Arc<Self> {
        let idx = CharIndex::new(&text);
        Arc::new(Self { text, idx })
    }
    pub fn slice(&self, a: usize, b: usize) -> &str {
        self.idx.slice(&self.text, a, b)
    }
}

/// The natural dyes offered for codes: name, colour on linen, colour on charcoal.
pub const DYES: [(&str, &str); 16] = [
    ("Madder", "#a8402f"),
    ("Weld", "#a98612"),
    ("Woad", "#4a7393"),
    ("Walnut", "#7a5534"),
    ("Cochineal", "#a62a55"),
    ("Lincoln green", "#3f7250"),
    ("Onion skin", "#bf6d1f"),
    ("Logwood", "#66497d"),
    ("Indigo", "#33497f"),
    ("Nettle", "#75822f"),
    ("Orchil", "#97508f"),
    ("Safflower", "#cc5f55"),
    ("Privet", "#2f7d7d"),
    ("Oak gall", "#5a5c63"),
    ("Cutch", "#94613c"),
    ("Lichen", "#8a8a52"),
];
