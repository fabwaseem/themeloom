// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! REFI-QDA project (`.qdpx`) and codebook (`.qdc`) exchange, version 1.0.
//!
//! What real files do, checked on published exports from ATLAS.ti, MAXQDA and NVivo: end
//! positions are exclusive, positions count code points, a Windows line break counts as two,
//! and a PDF passage appears twice with the same GUIDs, once as an area and once as text.
use super::anchor::{CharIndex, Normalised};
use super::model::*;
use super::xml::Xml;
use crate::error::{AppError, Result};
use roxmltree::{Document, Node};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const PROJECT_NS: &str = "urn:QDA-XML:project:1.0";
const CODEBOOK_NS: &str = "urn:QDA-XML:codebook:1.0";
/// The standard's limit for a file inside a package.
const MAX_FILE: u64 = i32::MAX as u64;
const MOST_MEDIA: u64 = 16 << 30;
const MAX_XML: u64 = 1 << 30;
/// GUIDs of sync points made only to carry a passage's exact position start like this.
const MADE: &str = "7e0e10a1";
const EXTRA: &str = "themeloom.json";

/// What an exchange did and could not do, in sentences for the user.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub origin: String,
    pub sources: usize,
    pub codes: usize,
    pub codings: usize,
    pub memos: usize,
    pub cases: usize,
    pub notes: Vec<String>,
}

/// What the standard has no place for. Other programs ignore this file.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Extra {
    examples: Vec<String>,
    codes: HashMap<String, ExtraCode>,
    marks: HashMap<String, Vec<Mark>>,
    originals: HashMap<String, String>,
    sources: Vec<String>,
    /// Links from memos to cases, themes and other memos, which the standard cannot hold.
    memo_links: Vec<(String, Target)>,
    findings: Vec<Finding>,
    evidence: Vec<Evidence>,
    journal: Vec<Entry>,
    earlier: Vec<Earlier>,
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct ExtraCode {
    definition: String,
    use_when: String,
    avoid_when: String,
    key: Option<String>,
}

pub fn count(n: usize, one: &str, many: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {many}") }
}

fn decode(bytes: &[u8]) -> String {
    let (enc, skip) = encoding_rs::Encoding::for_bom(bytes).unwrap_or((encoding_rs::UTF_8, 0));
    // The mark is dropped here, so positions start after it.
    enc.decode_without_bom_handling(&bytes[skip..]).0.into_owned()
}

fn parse(xml: &str) -> Result<Document<'_>> {
    super::xml_in::parse(xml).map_err(|e| e.hint("Export it again from the other program."))
}

// ---------------------------------------------------------------- reading

struct Reader<'r> {
    zip: ZipArchive<File>,
    names: HashMap<String, usize>,
    files: &'r Path,
    ids: HashMap<String, String>,
    out: Whole,
    report: Report,
    selections: HashMap<String, usize>,
    codings: HashSet<String>,
    known_codes: HashSet<String>,
    lost_codings: usize,
    lost_passages: usize,
    missing: Vec<String>,
    coded_notes: usize,
    own: bool,
}

type N<'a, 'i> = Node<'a, 'i>;

fn kids<'a, 'i: 'a>(n: N<'a, 'i>, tag: &'static str) -> impl Iterator<Item = N<'a, 'i>> {
    n.children().filter(move |c| c.is_element() && c.tag_name().name() == tag)
}
fn kid<'a, 'i>(n: N<'a, 'i>, tag: &str) -> Option<N<'a, 'i>> {
    n.children().find(|c| c.is_element() && c.tag_name().name() == tag)
}
fn text_of(n: N, tag: &str) -> String {
    kid(n, tag).map(|d| d.descendants().filter(|c| c.is_text()).filter_map(|c| c.text()).collect()).unwrap_or_default()
}
fn int(n: N, a: &str) -> Option<i64> {
    let v = n.attribute(a)?.trim();
    v.parse().ok().or_else(|| v.parse::<f64>().ok().filter(|f| f.is_finite()).map(|f| f.round() as i64))
}

impl Reader<'_> {
    /// One spelling for each GUID: lower case, no braces. Anything that is not a GUID gets a new one.
    fn id(&mut self, raw: &str) -> String {
        let t = raw.trim().trim_matches(['{', '}']).to_lowercase();
        if t.len() == 36 && uuid::Uuid::parse_str(&t).is_ok() {
            return t;
        }
        self.ids.entry(t).or_insert_with(new_id).clone()
    }
    fn guid(&mut self, n: N) -> String {
        match n.attribute("guid") {
            Some(g) => self.id(g),
            None => new_id(),
        }
    }
    fn user(&mut self, n: N, attr: &str) -> Option<String> {
        n.attribute(attr).filter(|v| !v.is_empty()).map(|v| self.id(v))
    }
    fn when(n: N, attr: &str) -> String {
        n.attribute(attr).filter(|v| v.len() >= 10).map_or_else(now, str::to_string)
    }
    fn entry(&self, path: &str) -> Option<usize> {
        let name = path.strip_prefix("internal://")?.trim_start_matches('/');
        let name = name.replace('\\', "/").to_lowercase();
        self.names.get(&format!("sources/{name}")).or_else(|| self.names.get(&name)).copied()
    }
    fn bytes(&mut self, path: &str) -> Option<Vec<u8>> {
        let i = self.entry(path)?;
        let f = self.zip.by_index(i).ok()?;
        if f.size() > MAX_XML {
            return None;
        }
        let mut b = Vec::new();
        f.take(MAX_XML).read_to_end(&mut b).ok()?;
        Some(b)
    }
    /// Copies a packed file into the project under a name of our own.
    fn copy(&mut self, id: &str, path: &str) -> Option<String> {
        let i = self.entry(path)?;
        let ext: String = path.rsplit_once('.').map(|x| x.1).unwrap_or("bin").chars().filter(char::is_ascii_alphanumeric).take(5).collect();
        let name = format!("{id}.{}", ext.to_lowercase());
        // More than any recording needs, and an end for a file that unpacks for ever.
        let mut f = self.zip.by_index(i).ok()?.take(MOST_MEDIA);
        let mut to = File::create(self.files.join(&name)).ok()?;
        std::io::copy(&mut f, &mut to).ok()?;
        Some(name)
    }

    fn raw_text(&mut self, n: N) -> Option<String> {
        if let Some(c) = kid(n, "PlainTextContent") {
            return Some(c.descendants().filter(|c| c.is_text()).filter_map(|c| c.text()).collect());
        }
        let path = n.attribute("plainTextPath")?.to_string();
        self.bytes(&path).map(|b| decode(&b))
    }

    fn note_refs(&mut self, n: N, kind: &str, id: &str, refs: &mut Vec<(String, Target)>) {
        for r in kids(n, "NoteRef") {
            if let Some(t) = r.attribute("targetGUID") {
                refs.push((self.id(t), Target { kind: kind.into(), id: id.into() }));
            }
        }
    }

    fn values(&mut self, n: N, kind: &str, id: &str) {
        for v in kids(n, "VariableValue") {
            let Some(a) = kid(v, "VariableRef").and_then(|r| r.attribute("targetGUID")) else { continue };
            let attribute_id = self.id(a);
            let value = ["TextValue", "BooleanValue", "IntegerValue", "FloatValue", "DateValue", "DateTimeValue"]
                .iter()
                .find(|t| kid(v, t).is_some())
                .map(|t| text_of(v, t))
                .unwrap_or_default();
            if !value.trim().is_empty() {
                self.out.values.push(Value { attribute_id, target_kind: kind.into(), target_id: id.into(), value: value.trim().into() });
            }
        }
    }

    /// Adds a selection, or completes one already read under the same GUID.
    fn selection(&mut self, n: N, s: Selection, refs: &mut Vec<(String, Target)>) {
        let id = s.id.clone();
        match self.selections.get(&id) {
            Some(&i) => {
                let old = &mut self.out.selections[i];
                old.start = old.start.or(s.start);
                old.end = old.end.or(s.end);
                old.page = old.page.or(s.page);
                (old.x1, old.y1, old.x2, old.y2) = (old.x1.or(s.x1), old.y1.or(s.y1), old.x2.or(s.x2), old.y2.or(s.y2));
                (old.t1, old.t2) = (old.t1.or(s.t1), old.t2.or(s.t2));
            }
            None => {
                self.selections.insert(id.clone(), self.out.selections.len());
                self.out.selections.push(s);
            }
        }
        self.note_refs(n, "selection", &id, refs);
        self.read_codings(n, &id, refs);
    }

    fn read_codings(&mut self, n: N, selection: &str, refs: &mut Vec<(String, Target)>) {
        for c in kids(n, "Coding") {
            let Some(code) = kid(c, "CodeRef").and_then(|r| r.attribute("targetGUID")) else { continue };
            let code_id = self.id(code);
            if !self.known_codes.contains(&code_id) {
                self.lost_codings += 1;
                continue;
            }
            let mut id = self.guid(c);
            if self.codings.contains(&id) {
                // The same coding again, as ATLAS.ti writes it, or a GUID used twice by mistake.
                if self.out.codings.iter().rev().any(|k| k.id == id && k.selection_id == selection && k.code_id == code_id) {
                    continue;
                }
                id = new_id();
            }
            self.codings.insert(id.clone());
            self.note_refs(c, "coding", &id, refs);
            let user_id = self.user(c, "creatingUser");
            self.out.codings.push(Coding { id, selection_id: selection.into(), code_id, user_id, created: Self::when(c, "creationDateTime"), example: false });
        }
    }

    fn base(&mut self, n: N, source: &str) -> Selection {
        Selection {
            id: self.guid(n),
            source_id: source.into(),
            name: n.attribute("name").unwrap_or_default().into(),
            comment: text_of(n, "Description"),
            created: Self::when(n, "creationDateTime"),
            created_by: self.user(n, "creatingUser"),
            ..Default::default()
        }
    }

    /// Codings attached to a whole source hang on a selection without a position.
    fn whole(&mut self, n: N, source: &str, refs: &mut Vec<(String, Target)>) {
        if kid(n, "Coding").is_none() {
            return;
        }
        let s = Selection { id: new_id(), source_id: source.into(), created: now(), ..Default::default() };
        let id = s.id.clone();
        self.out.selections.push(s);
        self.read_codings(n, &id, refs);
        if self.out.codings.last().is_none_or(|c| c.selection_id != id) {
            self.out.selections.pop();
        }
    }

    /// Text with its passages. Returns the stored text.
    fn text(&mut self, n: N, source: &str, refs: &mut Vec<(String, Target)>) -> Option<String> {
        let raw = self.raw_text(n)?;
        let norm = Normalised::new(&raw);
        let list: Vec<N> = kids(n, "PlainTextSelection").collect();
        let two = counts_breaks_as_two(&raw, &norm.text, &list);
        let len = norm.text.chars().count();
        for s in list {
            let (a, b) = (int(s, "startPosition"), int(s, "endPosition"));
            let (Some(a), Some(b)) = (a, b) else {
                self.lost_passages += 1;
                continue;
            };
            let place = |p: i64| if two { norm.map(p.max(0) as usize) } else { p.max(0) as usize };
            let (a, b) = (place(a.min(b)), place(a.max(b)).min(len));
            if a >= b {
                self.lost_passages += 1;
                continue;
            }
            let mut sel = self.base(s, source);
            (sel.start, sel.end) = (Some(a as i64), Some(b as i64));
            self.selection(s, sel, refs);
        }
        Some(norm.text)
    }

    fn transcript(&mut self, n: N, source: &str, refs: &mut Vec<(String, Target)>) -> Option<SourceBody> {
        let raw = self.raw_text(n)?;
        let norm = Normalised::new(&raw);
        let len = norm.text.chars().count() as i64;
        let mut points: HashMap<String, (Option<i64>, Option<i64>)> = HashMap::new();
        let mut sync = Vec::new();
        for p in kids(n, "SyncPoint") {
            let id = self.guid(p);
            let pos = int(p, "position").map(|v| (norm.map(v.max(0) as usize) as i64).min(len));
            let ms = int(p, "timeStamp");
            points.insert(id.clone(), (pos, ms));
            if let (Some(pos), Some(ms)) = (pos, ms)
                && !(self.own && id.starts_with(MADE))
            {
                sync.push(Sync { id, pos, ms });
            }
        }
        for s in kids(n, "TranscriptSelection") {
            let ends = ["fromSyncPoint", "toSyncPoint"].map(|a| s.attribute(a).map(|v| self.id(v)).and_then(|id| points.get(&id).copied()));
            let [Some(from), Some(to)] = ends else {
                self.lost_passages += 1;
                continue;
            };
            let mut sel = self.base(s, source);
            if let (Some(a), Some(b)) = (from.0, to.0)
                && a < b
            {
                (sel.start, sel.end) = (Some(a), Some(b));
            } else if let (Some(a), Some(b)) = (from.1, to.1)
                && a < b
            {
                (sel.t1, sel.t2) = (Some(a), Some(b));
            } else {
                self.lost_passages += 1;
                continue;
            }
            self.selection(s, sel, refs);
        }
        self.note_refs(n, "source", source, refs);
        sync.sort_by_key(|s| (s.pos, s.ms));
        Some(SourceBody { text: Some(norm.text), sync, ..Default::default() })
    }

    fn source(&mut self, n: N, refs: &mut Vec<(String, Target)>) {
        let kind = match n.tag_name().name() {
            "TextSource" => "text",
            "PictureSource" => "image",
            "PDFSource" => "pdf",
            "AudioSource" => "audio",
            "VideoSource" => "video",
            _ => return,
        };
        let mut id = self.guid(n);
        if self.out.bodies.contains_key(&id) {
            id = new_id();
        }
        let name = n.attribute("name").filter(|s| !s.trim().is_empty()).unwrap_or("Untitled").to_string();
        let mut body = SourceBody::default();
        let mut extra: Vec<(Source, SourceBody)> = vec![];
        let path = n.attribute(if kind == "text" { "richTextPath" } else { "path" }).unwrap_or_default().to_string();
        let file = self.copy(&id, &path);
        if file.is_none() && kind != "text" {
            self.missing.push(name.clone());
        }
        let source = Source {
            id: id.clone(),
            kind: kind.into(),
            name: name.clone(),
            description: text_of(n, "Description"),
            created: Self::when(n, "creationDateTime"),
            modified: Self::when(n, "modifiedDateTime"),
            created_by: self.user(n, "creatingUser"),
            sort: self.out.sources.len() as f64,
            file: file.clone(),
            ..Default::default()
        };
        match kind {
            "text" => {
                body.text = self.text(n, &id, refs);
                if let Some(f) = file.as_ref().filter(|f| f.ends_with(".docx"))
                    && let Ok(rich) = std::fs::read(self.files.join(f)).map_err(AppError::from).and_then(|b| super::readers::docx::read(&b))
                {
                    match &body.text {
                        // Bold and headings are only known to fit when the words match exactly.
                        Some(t) if *t == rich.text => body.marks = rich.marks,
                        Some(_) => {}
                        None => (body.text, body.marks) = (Some(rich.text), rich.marks),
                    }
                }
                if body.text.is_none() {
                    self.missing.push(name.clone());
                    body.text = Some(String::new());
                }
            }
            "image" => {
                if let Some(d) = kid(n, "TextDescription") {
                    body.text = self.text(d, &id, refs);
                }
                for s in kids(n, "PictureSelection") {
                    self.region(s, &id, None, refs);
                }
            }
            "pdf" => {
                for s in kids(n, "PDFSelection") {
                    let page = int(s, "page").unwrap_or(0) + 1;
                    self.region(s, &id, Some(page), refs);
                }
                if let Some(d) = kid(n, "Representation") {
                    body.text = self.text(d, &id, refs);
                }
            }
            _ => {
                for s in kids(n, "AudioSelection").chain(kids(n, "VideoSelection")) {
                    let mut sel = self.base(s, &id);
                    let (Some(a), Some(b)) = (int(s, "begin"), int(s, "end")) else {
                        self.lost_passages += 1;
                        continue;
                    };
                    (sel.t1, sel.t2) = (Some(a.min(b).max(0)), Some(a.max(b).max(0)));
                    self.selection(s, sel, refs);
                }
                for (i, t) in kids(n, "Transcript").enumerate() {
                    if i == 0 {
                        body = self.transcript(t, &id, refs).unwrap_or_default();
                    } else {
                        let other = new_id();
                        if let Some(b) = self.transcript(t, &other, refs) {
                            let title = t.attribute("name").filter(|s| !s.is_empty()).map_or_else(|| format!("{name} (transcript {})", i + 1), str::to_string);
                            let s = Source { id: other, kind: "text".into(), name: title, file: None, description: String::new(), ..source.clone() };
                            extra.push((s, b));
                        }
                    }
                }
            }
        }
        self.whole(n, &id, refs);
        self.note_refs(n, "source", &id, refs);
        self.values(n, "source", &id);
        self.out.bodies.insert(id, body);
        self.out.sources.push(source);
        if !extra.is_empty() {
            self.report.notes.push(format!("“{name}” had more than one transcript. The others were added as separate texts."));
        }
        for (s, b) in extra {
            self.out.bodies.insert(s.id.clone(), b);
            self.out.sources.push(s);
        }
    }

    fn region(&mut self, n: N, source: &str, page: Option<i64>, refs: &mut Vec<(String, Target)>) {
        let v = ["firstX", "firstY", "secondX", "secondY"].map(|a| int(n, a).map(|v| v as f64));
        if v.contains(&None) {
            self.lost_passages += 1;
            return;
        }
        let mut s = self.base(n, source);
        s.page = page;
        [s.x1, s.y1, s.x2, s.y2] = v;
        self.selection(n, s, refs);
    }

    fn code(&mut self, n: N, parent: Option<&str>, inherited: Option<&str>, order: &mut usize, refs: &mut Vec<(String, Target)>) {
        let mut id = self.guid(n);
        if self.known_codes.contains(&id) {
            id = new_id();
        }
        self.known_codes.insert(id.clone());
        let colour = n.attribute("color").and_then(long_colour).or_else(|| inherited.map(str::to_string));
        let (definition, use_when, avoid_when) = split_definition(&text_of(n, "Description"));
        self.note_refs(n, "code", &id, refs);
        let shown = colour.clone().unwrap_or_else(|| DYES[*order % DYES.len()].1.to_string());
        self.out.codes.push(Code {
            id: id.clone(),
            parent_id: parent.map(str::to_string),
            sort: *order as f64,
            name: n.attribute("name").unwrap_or("Untitled").trim().into(),
            colour: shown.clone(),
            definition,
            use_when,
            avoid_when,
            codable: !matches!(n.attribute("isCodable"), Some("false" | "0")),
            key: None,
            created: now(),
        });
        *order += 1;
        for c in kids(n, "Code") {
            self.code(c, Some(&id), Some(&shown), order, refs);
        }
    }

    fn sets(&mut self, n: N) {
        for (i, s) in kids(n, "Set").enumerate() {
            let id = self.guid(s);
            let mut members = vec![];
            for (tag, kind) in [("MemberCode", "code"), ("MemberSource", "source"), ("MemberNote", "memo")] {
                for m in kids(s, tag) {
                    // Projects say targetGUID here and codebooks say guid.
                    if let Some(g) = m.attribute("targetGUID").or_else(|| m.attribute("guid")) {
                        members.push(Target { kind: kind.into(), id: self.id(g) });
                    }
                }
            }
            let theme = members.iter().any(|m| m.kind == "code") || members.is_empty();
            self.out.sets.push(Set {
                id,
                name: s.attribute("name").unwrap_or("Untitled").into(),
                description: text_of(s, "Description"),
                kind: if theme { "theme" } else { "group" }.into(),
                sort: i as f64,
                members,
            });
        }
    }
}

/// Some programs count `\r\n` as one character. Passage names often repeat the passage, and
/// that shows which way fits. Without a hint, both characters count, as the standard says.
fn counts_breaks_as_two(raw: &str, stored: &str, list: &[N]) -> bool {
    if raw.chars().count() == stored.chars().count() {
        return true;
    }
    let (ri, si) = (CharIndex::new(raw), CharIndex::new(stored));
    let flat = |s: &str| s.chars().filter(|c| !c.is_whitespace()).take(12).collect::<String>();
    let (mut two, mut one) = (0, 0);
    for n in list {
        let (Some(name), Some(a), Some(b)) = (n.attribute("name"), int(*n, "startPosition"), int(*n, "endPosition")) else { continue };
        let want = flat(name);
        if want.chars().count() < 6 || a < 0 || b < a {
            continue;
        }
        two += usize::from(flat(ri.slice(raw, a as usize, b as usize)) == want);
        one += usize::from(flat(si.slice(stored, a as usize, b as usize)) == want);
    }
    // Positions past the end of the shorter text can only mean the longer count.
    two >= one || list.iter().any(|n| int(*n, "endPosition").is_some_and(|e| e > si.len as i64 && e <= ri.len as i64))
}

fn long_colour(c: &str) -> Option<String> {
    let h = c.trim().strip_prefix('#')?;
    if !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    match h.len() {
        6 => Some(format!("#{}", h.to_lowercase())),
        3 => Some(format!("#{}", h.chars().flat_map(|c| [c, c]).collect::<String>().to_lowercase())),
        _ => None,
    }
}

const USE: &str = "\n\nUse when: ";
const AVOID: &str = "\n\nDo not use when: ";

fn join_definition(c: &Code) -> String {
    let mut s = c.definition.clone();
    if !c.use_when.is_empty() {
        s.push_str(USE);
        s.push_str(&c.use_when);
    }
    if !c.avoid_when.is_empty() {
        s.push_str(AVOID);
        s.push_str(&c.avoid_when);
    }
    s
}
fn split_definition(s: &str) -> (String, String, String) {
    let (rest, avoid) = s.split_once(AVOID).unwrap_or((s, ""));
    let (def, used) = rest.split_once(USE).unwrap_or((rest, ""));
    (def.into(), used.into(), avoid.into())
}

fn open_zip(path: &Path) -> Result<ZipArchive<File>> {
    Ok(ZipArchive::new(File::open(path)?)?)
}

/// Reads a `.qdpx`. Packed files are copied into `files`.
pub fn read_project(path: &Path, files: &Path) -> Result<(Whole, Report)> {
    let mut zip = open_zip(path)?;
    let mut names = HashMap::new();
    for i in 0..zip.len() {
        if let Ok(f) = zip.by_index_raw(i)
            && let Ok(name) = f.name()
        {
            names.insert(name.replace('\\', "/").to_lowercase(), i);
        }
    }
    let qde = names
        .iter()
        .filter(|(n, _)| n.ends_with(".qde") && !n.contains('/'))
        .map(|(_, i)| *i)
        .next()
        .ok_or_else(|| AppError::format("This package holds no REFI-QDA project.").hint("Choose a .qdpx file exported by NVivo, ATLAS.ti, MAXQDA or another REFI-QDA program."))?;
    let mut bytes = Vec::new();
    zip.by_index(qde)?.take(MAX_XML).read_to_end(&mut bytes)?;
    let xml = decode(&bytes);
    drop(bytes);
    let doc = parse(&xml)?;
    let root = doc.root_element();
    if root.tag_name().name() != "Project" {
        return Err(AppError::format("This file is not a REFI-QDA project.").hint("For a .qdc codebook, use Import codebook."));
    }
    let origin = root.attribute("origin").unwrap_or("Unknown program").to_string();
    let mut r = Reader {
        zip,
        names,
        files,
        ids: HashMap::new(),
        out: Whole::default(),
        report: Report { origin: origin.clone(), ..Default::default() },
        selections: HashMap::new(),
        codings: HashSet::new(),
        known_codes: HashSet::new(),
        lost_codings: 0,
        lost_passages: 0,
        missing: vec![],
        coded_notes: 0,
        own: origin.starts_with("Themeloom"),
    };
    let mut refs: Vec<(String, Target)> = vec![];

    if let Some(u) = kid(root, "Users") {
        for (i, n) in kids(u, "User").enumerate() {
            let id = r.guid(n);
            let short = n.attribute("id").unwrap_or_default().trim();
            let name = n.attribute("name").map(str::trim).filter(|s| !s.is_empty()).or((!short.is_empty()).then_some(short)).map_or_else(|| format!("Coder {}", i + 1), str::to_string);
            let initials = if (1..=3).contains(&short.chars().count()) { short.to_string() } else { crate::db::initials(&name) };
            if !r.out.users.iter().any(|x| x.id == id) {
                r.out.users.push(User { id, name, initials });
            }
        }
    }
    if let Some(c) = kid(root, "CodeBook").and_then(|c| kid(c, "Codes")) {
        let mut order = 0;
        for n in kids(c, "Code") {
            r.code(n, None, None, &mut order, &mut refs);
        }
    }
    if let Some(v) = kid(root, "Variables") {
        for (i, n) in kids(v, "Variable").enumerate() {
            let id = r.guid(n);
            r.out.attributes.push(Attribute {
                id,
                name: n.attribute("name").unwrap_or("Untitled").into(),
                kind: n.attribute("typeOfVariable").filter(|t| TYPES.contains(t)).unwrap_or("Text").into(),
                description: text_of(n, "Description"),
                sort: i as f64,
            });
        }
    }
    if let Some(s) = kid(root, "Sources") {
        for n in s.children().filter(Node::is_element) {
            r.source(n, &mut refs);
        }
    }
    if let Some(c) = kid(root, "Cases") {
        for (i, n) in kids(c, "Case").enumerate() {
            let id = r.guid(n);
            r.values(n, "case", &id);
            r.note_refs(n, "case", &id, &mut refs);
            for s in kids(n, "SourceRef") {
                let source_id = r.id(s.attribute("targetGUID").unwrap_or_default());
                if r.out.bodies.contains_key(&source_id) {
                    r.out.case_links.push(CaseLink { id: new_id(), case_id: id.clone(), source_id, selection_id: None });
                }
            }
            for s in kids(n, "SelectionRef") {
                let sel = r.id(s.attribute("targetGUID").unwrap_or_default());
                if let Some(&k) = r.selections.get(&sel) {
                    let source_id = r.out.selections[k].source_id.clone();
                    r.out.case_links.push(CaseLink { id: new_id(), case_id: id.clone(), source_id, selection_id: Some(sel) });
                }
            }
            r.out.cases.push(Case { id, name: n.attribute("name").unwrap_or("Untitled").into(), description: text_of(n, "Description"), sort: i as f64 });
        }
    }
    if let Some(s) = kid(root, "Notes") {
        for n in kids(s, "Note") {
            let id = r.guid(n);
            let body = r.raw_text(n).map(|t| Normalised::new(&t).text).unwrap_or_else(|| text_of(n, "Description"));
            r.coded_notes += n.descendants().filter(|c| c.is_element() && c.tag_name().name() == "Coding").count();
            let created_by = r.user(n, "creatingUser");
            r.out.memos.push(Memo {
                id,
                title: n.attribute("name").filter(|s| !s.trim().is_empty()).unwrap_or("Untitled memo").into(),
                body,
                created: Reader::when(n, "creationDateTime"),
                modified: Reader::when(n, "modifiedDateTime"),
                created_by,
                links: vec![],
            });
        }
    }
    if let Some(s) = kid(root, "Links") {
        for n in kids(s, "Link") {
            let id = r.guid(n);
            let (Some(a), Some(b)) = (n.attribute("originGUID"), n.attribute("targetGUID")) else { continue };
            let (origin, target) = (r.id(a), r.id(b));
            r.out.links.push(Link {
                id,
                name: n.attribute("name").unwrap_or_default().into(),
                direction: n.attribute("direction").filter(|d| ["Associative", "OneWay", "Bidirectional"].contains(d)).unwrap_or("Associative").into(),
                colour: n.attribute("color").and_then(long_colour),
                origin,
                target,
            });
        }
    }
    if let Some(s) = kid(root, "Sets") {
        r.sets(s);
    }
    if let Some(g) = kid(root, "Graphs").filter(|g| g.tag_name().namespace() == Some(PROJECT_NS)) {
        let raw = &xml[g.range()];
        // With a namespace prefix the piece would not stand on its own.
        if raw.starts_with("<Graphs") {
            let n = kids(g, "Graph").count();
            r.out.graphs = Some(raw.to_string());
            r.report.notes.push(format!("{} kept for export. Themeloom does not draw them.", count(n, "diagram was", "diagrams were")));
        }
    }
    let mut project = Project {
        id: new_id(),
        name: root.attribute("name").filter(|s| !s.trim().is_empty()).unwrap_or("Imported project").into(),
        description: text_of(root, "Description"),
        created: Reader::when(root, "creationDateTime"),
        modified: now(),
        ..Default::default()
    };
    r.note_refs(root, "project", "project", &mut refs);
    if r.out.users.is_empty() {
        r.out.users.push(User { id: new_id(), name: "Coder 1".into(), initials: "C1".into() });
    }
    project.user_id = r.user(root, "creatingUserGUID").filter(|u| r.out.users.iter().any(|x| x.id == *u)).unwrap_or_else(|| r.out.users[0].id.clone());
    r.out.project = project;

    let at: HashMap<String, usize> = r.out.memos.iter().enumerate().map(|(i, m)| (m.id.clone(), i)).collect();
    for (note, target) in refs {
        if let Some(&i) = at.get(&note)
            && !r.out.memos[i].links.contains(&target)
        {
            r.out.memos[i].links.push(target);
        }
    }
    unique_ids(&mut r.out);
    if r.own
        && let Some(&i) = r.names.get(EXTRA)
        && let Ok(f) = r.zip.by_index(i)
        && let Ok(x) = serde_json::from_reader::<_, Extra>(f.take(MAX_XML))
    {
        restore(&mut r.out, x);
    }
    let mut say = |n: usize, s: String| {
        if n > 0 {
            r.report.notes.push(s);
        }
    };
    say(r.lost_passages, format!("{} left out because the position does not exist in the text.", count(r.lost_passages, "passage was", "passages were")));
    say(r.lost_codings, format!("{} left out because the code is not in the file.", count(r.lost_codings, "coding was", "codings were")));
    say(r.coded_notes, format!("{} on memos left out. Themeloom does not code memos.", count(r.coded_notes, "coding", "codings")));
    let shown: Vec<_> = r.missing.iter().take(3).map(|s| format!("“{s}”")).collect();
    say(r.missing.len(), format!("{} not inside the package ({}{}). Open the source to locate the file.", count(r.missing.len(), "file is", "files are"), shown.join(", "), if r.missing.len() > 3 { ", …" } else { "" }));
    r.report.sources = r.out.sources.len();
    r.report.codes = r.out.codes.len();
    r.report.codings = r.out.codings.len();
    r.report.memos = r.out.memos.len();
    r.report.cases = r.out.cases.len();
    Ok((r.out, r.report))
}

/// Drops repeats that would clash in storage and pointers to things that do not exist.
fn unique_ids(w: &mut Whole) {
    fn once<T>(v: &mut Vec<T>, key: impl Fn(&T) -> String) {
        let mut seen = HashSet::new();
        v.retain(|x| seen.insert(key(x)));
    }
    once(&mut w.memos, |x| x.id.clone());
    once(&mut w.cases, |x| x.id.clone());
    once(&mut w.attributes, |x| x.id.clone());
    once(&mut w.sets, |x| x.id.clone());
    once(&mut w.links, |x| x.id.clone());
    let attributes: HashSet<_> = w.attributes.iter().map(|a| a.id.clone()).collect();
    w.values.retain(|v| attributes.contains(&v.attribute_id));
    let codes: HashSet<_> = w.codes.iter().map(|c| c.id.clone()).collect();
    let memos: HashSet<_> = w.memos.iter().map(|c| c.id.clone()).collect();
    for s in &mut w.sets {
        s.members.retain(|m| match m.kind.as_str() {
            "code" => codes.contains(&m.id),
            "source" => w.bodies.contains_key(&m.id),
            _ => memos.contains(&m.id),
        });
    }
}

/// What only Themeloom writes. The file may come from anywhere, so nothing in it is trusted.
fn restore(w: &mut Whole, mut x: Extra) {
    let mut seen = HashSet::new();
    x.findings.retain(|f| uuid::Uuid::parse_str(&f.id).is_ok() && !f.claim.trim().is_empty() && seen.insert(f.id.clone()));
    // For other programs each finding was also written as a memo.
    w.memos.retain(|m| !seen.contains(&m.id));
    let targets: HashSet<&str> = w.codes.iter().map(|c| c.id.as_str()).chain(w.sets.iter().map(|s| s.id.as_str())).collect();
    for f in &mut x.findings {
        f.rests.retain(|t| targets.contains(t.id.as_str()) && matches!(t.kind.as_str(), "code" | "set"));
    }
    let mut ends: HashSet<(&str, String)> = w.sets.iter().map(|s| ("set", s.id.clone())).collect();
    ends.extend(w.cases.iter().map(|c| ("case", c.id.clone())));
    ends.extend(w.memos.iter().map(|m| ("memo", m.id.clone())));
    for (memo, l) in x.memo_links {
        if let Some(m) = w.memos.iter_mut().find(|m| m.id == memo)
            && ends.contains(&(l.kind.as_str(), l.id.clone()))
            && !m.links.contains(&l)
        {
            m.links.push(l);
        }
    }
    let places: HashSet<&str> = w.selections.iter().map(|s| s.id.as_str()).collect();
    let mut pairs = HashSet::new();
    x.evidence.retain(|e| {
        seen.contains(&e.finding_id)
            && places.contains(e.selection_id.as_str())
            && matches!(e.stance.as_str(), "for" | "against" | "aside")
            && pairs.insert((e.finding_id.clone(), e.selection_id.clone()))
    });
    for e in &mut x.evidence {
        e.id = new_id();
    }
    let codings: HashSet<&str> = w.codings.iter().map(|c| c.id.as_str()).collect();
    x.earlier.retain(|e| codings.contains(e.coding_id.as_str()));
    (w.findings, w.evidence, w.journal, w.earlier) = (std::mem::take(&mut x.findings), std::mem::take(&mut x.evidence), std::mem::take(&mut x.journal), std::mem::take(&mut x.earlier));
    let examples: HashSet<_> = x.examples.iter().collect();
    for c in &mut w.codings {
        c.example = examples.contains(&c.id);
    }
    for c in &mut w.codes {
        if let Some(e) = x.codes.remove(&c.id) {
            (c.definition, c.use_when, c.avoid_when, c.key) = (e.definition, e.use_when, e.avoid_when, e.key);
        }
    }
    let order: HashMap<_, _> = x.sources.iter().enumerate().map(|(i, s)| (s.as_str(), i)).collect();
    for s in &mut w.sources {
        s.original_name = x.originals.remove(&s.id);
        s.sort = order.get(s.id.as_str()).map_or(s.sort, |i| *i as f64);
    }
    for (id, marks) in x.marks {
        if let Some(b) = w.bodies.get_mut(&id) {
            b.marks = marks;
        }
    }
}

pub const TYPES: [&str; 6] = ["Text", "Boolean", "Integer", "Float", "Date", "DateTime"];

/// The value as REFI-QDA wants it, or `None` when it does not fit the type.
pub fn typed(kind: &str, value: &str) -> Option<String> {
    let v = value.trim();
    match kind {
        "Integer" => v.parse::<i64>().ok().map(|n| n.to_string()),
        "Float" => {
            let v = v.replace(',', ".");
            let plain = !v.contains(['e', 'E']) && v.parse::<f64>().is_ok_and(f64::is_finite);
            plain.then_some(v)
        }
        "Boolean" => match v.to_lowercase().as_str() {
            "true" | "yes" | "1" => Some("true".into()),
            "false" | "no" | "0" => Some("false".into()),
            _ => None,
        },
        "Date" => chrono::NaiveDate::parse_from_str(v.get(..10)?, "%Y-%m-%d").ok().map(|d| d.format("%Y-%m-%d").to_string()),
        "DateTime" => {
            let ok = chrono::NaiveDateTime::parse_from_str(v.get(..19)?, "%Y-%m-%dT%H:%M:%S").is_ok();
            ok.then(|| v.to_string())
        }
        _ => Some(v.to_string()),
    }
}

// ---------------------------------------------------------------- writing

/// A GUID made from another one, always the same for the same input.
fn derived(id: &str, tag: &str) -> String {
    use sha2::{Digest, Sha256};
    let h = Sha256::digest(format!("{id}/{tag}").as_bytes());
    let hex: String = h.iter().take(12).map(|b| format!("{b:02x}")).collect();
    format!("{MADE}-{}-{}-{}-{}", &hex[..4], &hex[4..8], &hex[8..12], &hex[12..24])
}

fn date(s: &str) -> Option<&str> {
    chrono::NaiveDateTime::parse_from_str(s.get(..19)?, "%Y-%m-%dT%H:%M:%S").ok().map(|_| s)
}

struct Writer<'w> {
    w: &'w Whole,
    x: Xml,
    users: HashSet<&'w str>,
    by_selection: HashMap<&'w str, Vec<&'w Coding>>,
    by_source: HashMap<&'w str, Vec<&'w Selection>>,
    notes: HashMap<&'w str, Vec<&'w str>>,
    report: Report,
}

impl<'w> Writer<'w> {
    fn note_refs(&mut self, id: &str) {
        for m in self.notes.get(id).cloned().unwrap_or_default() {
            self.x.start("NoteRef").attr("targetGUID", m).end();
        }
    }
    fn stamp(&mut self, created_by: Option<&str>, created: &str) {
        let by = created_by.filter(|u| self.users.contains(u));
        self.x.attr_some("creatingUser", by).attr_some("creationDateTime", date(created));
    }
    fn codings(&mut self, selection: &str) {
        for c in self.by_selection.get(selection).cloned().unwrap_or_default() {
            self.x.start("Coding").attr("guid", &c.id);
            self.stamp(c.user_id.as_deref(), &c.created);
            self.x.start("CodeRef").attr("targetGUID", &c.code_id).end();
            self.note_refs(&c.id);
            self.x.end();
        }
    }
    fn open_selection(&mut self, tag: &'static str, s: &Selection) {
        self.x.start(tag).attr("guid", &s.id).attr_some("name", Some(&s.name));
        self.stamp(s.created_by.as_deref(), &s.created);
    }
    fn close_selection(&mut self, s: &Selection) {
        self.x.leaf("Description", &s.comment);
        self.codings(&s.id);
        self.note_refs(&s.id);
        self.x.end();
    }
    fn text_selections(&mut self, list: &[&Selection]) {
        for s in list {
            if let Some((a, b)) = s.text() {
                self.open_selection("PlainTextSelection", s);
                self.x.attr("startPosition", &a.to_string()).attr("endPosition", &b.to_string());
                self.close_selection(s);
            }
        }
    }
    fn values(&mut self, kind: &str, id: &str) {
        let w = self.w;
        for v in w.values.iter().filter(|v| v.target_kind == kind && v.target_id == id) {
            let Some(a) = w.attributes.iter().find(|a| a.id == v.attribute_id) else { continue };
            let Some(text) = typed(&a.kind, &v.value) else {
                self.report.notes.push(format!("The value “{}” for “{}” does not fit its type and was left out.", v.value, a.name));
                continue;
            };
            let tag = match a.kind.as_str() {
                "Boolean" => "BooleanValue",
                "Integer" => "IntegerValue",
                "Float" => "FloatValue",
                "Date" => "DateValue",
                "DateTime" => "DateTimeValue",
                _ => "TextValue",
            };
            self.x.start("VariableValue").start("VariableRef").attr("targetGUID", &v.attribute_id).end();
            self.x.start(tag).text(&text).end().end();
        }
    }
    fn code(&mut self, c: &Code, project: bool) {
        self.x.start("Code").attr("guid", &c.id).attr("name", &c.name).attr("isCodable", if c.codable { "true" } else { "false" });
        self.x.attr_some("color", long_colour(&c.colour).as_deref());
        self.x.leaf("Description", &join_definition(c));
        if project {
            self.note_refs(&c.id);
        }
        let w = self.w;
        for k in w.codes.iter().filter(|k| k.parent_id.as_deref() == Some(&c.id)) {
            self.code(k, project);
        }
        self.x.end();
    }
    fn codes(&mut self, project: bool) {
        let w = self.w;
        self.x.start("Codes");
        for c in w.codes.iter().filter(|c| c.parent_id.is_none()) {
            self.code(c, project);
        }
        self.x.end();
    }

    fn transcript(&mut self, s: &Source, body: &SourceBody, list: &[&Selection]) {
        self.x.start("Transcript").attr("guid", &derived(&s.id, "transcript")).attr("name", &s.name);
        self.x.attr("plainTextPath", &format!("internal://{}.txt", s.id));
        // Every passage needs a point at its exact start and end.
        let mut at: HashMap<i64, String> = HashMap::new();
        let mut points: Vec<(i64, Option<i64>, String)> = vec![];
        for p in &body.sync {
            at.entry(p.pos).or_insert_with(|| p.id.clone());
            points.push((p.pos, Some(p.ms), p.id.clone()));
        }
        for x in list {
            if let Some((a, b)) = x.text() {
                for pos in [a as i64, b as i64] {
                    if let std::collections::hash_map::Entry::Vacant(e) = at.entry(pos) {
                        let id = derived(&s.id, &format!("sync {pos}"));
                        e.insert(id.clone());
                        points.push((pos, time_at(&body.sync, pos), id));
                    }
                }
            }
        }
        points.sort_by_key(|p| (p.0, p.1));
        for (pos, ms, id) in &points {
            self.x.start("SyncPoint").attr("guid", id).attr_some("timeStamp", ms.map(|m| m.to_string()).as_deref()).attr("position", &pos.to_string()).end();
        }
        for x in list {
            if let Some((a, b)) = x.text() {
                self.open_selection("TranscriptSelection", x);
                self.x.attr("fromSyncPoint", &at[&(a as i64)]).attr("toSyncPoint", &at[&(b as i64)]);
                self.close_selection(x);
            }
        }
        self.x.end();
    }

    fn source(&mut self, s: &Source, path: Option<&str>) {
        let tag = match s.kind.as_str() {
            "image" => "PictureSource",
            "pdf" => "PDFSource",
            "audio" => "AudioSource",
            "video" => "VideoSource",
            _ => "TextSource",
        };
        let w = self.w;
        let empty = SourceBody::default();
        let body = w.bodies.get(&s.id).unwrap_or(&empty);
        let list = self.by_source.get(s.id.as_str()).cloned().unwrap_or_default();
        let txt = format!("internal://{}.txt", s.id);
        self.x.start(tag).attr("guid", &s.id).attr("name", &s.name);
        if tag == "TextSource" {
            self.x.attr("plainTextPath", &txt);
        } else {
            self.x.attr_some("path", path);
        }
        self.stamp(s.created_by.as_deref(), &s.created);
        self.x.attr_some("modifiedDateTime", date(&s.modified));
        self.x.leaf("Description", &s.description);
        match tag {
            "TextSource" => self.text_selections(&list),
            "PictureSource" => {
                if body.text.is_some() {
                    self.x.start("TextDescription").attr("guid", &derived(&s.id, "text")).attr("name", &s.name).attr("plainTextPath", &txt);
                    self.text_selections(&list);
                    self.x.end();
                }
                self.regions("PictureSelection", &list);
            }
            "PDFSource" => {
                self.regions("PDFSelection", &list);
                if body.text.is_some() {
                    self.x.start("Representation").attr("guid", &s.id).attr("name", &s.name).attr("plainTextPath", &txt);
                    self.text_selections(&list);
                    self.x.end();
                }
            }
            _ => {
                if body.text.is_some() {
                    self.transcript(s, body, &list);
                }
                for x in &list {
                    if let Some((a, b)) = x.time() {
                        self.open_selection(if tag == "AudioSource" { "AudioSelection" } else { "VideoSelection" }, x);
                        self.x.attr("begin", &a.to_string()).attr("end", &b.to_string());
                        self.close_selection(x);
                    }
                }
            }
        }
        for x in list.iter().filter(|x| x.is_whole()) {
            self.codings(&x.id);
        }
        self.note_refs(&s.id);
        self.values("source", &s.id);
        self.x.end();
    }
    fn regions(&mut self, tag: &'static str, list: &[&Selection]) {
        for s in list {
            // The corners keep the order they were drawn or imported in.
            if let (Some(a), Some(b), Some(c), Some(d)) = (s.x1, s.y1, s.x2, s.y2) {
                self.open_selection(tag, s);
                if tag == "PDFSelection" {
                    self.x.attr("page", &(s.page.unwrap_or(1) - 1).max(0).to_string());
                }
                for (n, v) in [("firstX", a), ("firstY", b), ("secondX", c), ("secondY", d)] {
                    self.x.attr(n, &(v.round() as i64).to_string());
                }
                self.close_selection(s);
            }
        }
    }
}

/// Time at a text position, on a straight line between the points around it.
pub fn time_at(sync: &[Sync], pos: i64) -> Option<i64> {
    let after = sync.partition_point(|p| p.pos <= pos);
    match (after.checked_sub(1).map(|i| &sync[i]), sync.get(after)) {
        (Some(a), Some(b)) if b.pos > a.pos => Some(a.ms + (b.ms - a.ms) * (pos - a.pos) / (b.pos - a.pos)),
        (Some(a), _) => Some(a.ms),
        (None, Some(b)) => Some(b.ms),
        (None, None) => None,
    }
}

fn writer<'w>(w: &'w Whole) -> Writer<'w> {
    let mut by_selection: HashMap<&str, Vec<&Coding>> = HashMap::new();
    for c in &w.codings {
        by_selection.entry(&c.selection_id).or_default().push(c);
    }
    let mut by_source: HashMap<&str, Vec<&Selection>> = HashMap::new();
    for s in &w.selections {
        by_source.entry(&s.source_id).or_default().push(s);
    }
    let mut notes: HashMap<&str, Vec<&str>> = HashMap::new();
    for m in &w.memos {
        for t in &m.links {
            notes.entry(&t.id).or_default().push(&m.id);
        }
    }
    Writer { w, x: Xml::new(), users: w.users.iter().map(|u| u.id.as_str()).collect(), by_selection, by_source, notes, report: Report::default() }
}

/// The `<Project>` document. `paths` holds the packed name of each media file.
pub fn project_xml(w: &Whole, paths: &HashMap<String, String>, origin: &str) -> (String, Report) {
    let mut k = writer(w);
    let p = &w.project;
    k.x.start("Project").attr("name", &p.name).attr("origin", origin);
    let user = Some(p.user_id.as_str()).filter(|u| k.users.contains(u));
    k.x.attr_some("creatingUserGUID", user).attr_some("creationDateTime", date(&p.created)).attr_some("modifiedDateTime", date(&p.modified));
    k.x.attr("xmlns", PROJECT_NS);
    if !w.users.is_empty() {
        k.x.start("Users");
        for u in &w.users {
            k.x.start("User").attr("guid", &u.id).attr("name", &u.name).attr_some("id", Some(&u.initials)).end();
        }
        k.x.end();
    }
    if !w.codes.is_empty() {
        k.x.start("CodeBook");
        k.codes(true);
        k.x.end();
    }
    if !w.attributes.is_empty() {
        k.x.start("Variables");
        for a in &w.attributes {
            k.x.start("Variable").attr("guid", &a.id).attr("name", &a.name).attr("typeOfVariable", if TYPES.contains(&a.kind.as_str()) { &a.kind } else { "Text" });
            k.x.leaf("Description", &a.description).end();
        }
        k.x.end();
    }
    if !w.cases.is_empty() {
        k.x.start("Cases");
        for c in &w.cases {
            k.x.start("Case").attr("guid", &c.id).attr("name", &c.name);
            k.x.leaf("Description", &c.description);
            k.values("case", &c.id);
            let links: Vec<_> = w.case_links.iter().filter(|l| l.case_id == c.id).collect();
            for l in links.iter().filter(|l| l.selection_id.is_none()) {
                k.x.start("SourceRef").attr("targetGUID", &l.source_id).end();
            }
            for s in links.iter().filter_map(|l| l.selection_id.as_ref()) {
                k.x.start("SelectionRef").attr("targetGUID", s).end();
            }
            k.x.end();
        }
        k.x.end();
    }
    if !w.sources.is_empty() {
        k.x.start("Sources");
        for s in &w.sources {
            k.source(s, paths.get(&s.id).map(String::as_str));
        }
        k.x.end();
    }
    if !w.memos.is_empty() {
        k.x.start("Notes");
        for m in &w.memos {
            k.x.start("Note").attr("guid", &m.id).attr("name", &m.title).attr("plainTextPath", &format!("internal://{}.txt", m.id));
            k.stamp(m.created_by.as_deref(), &m.created);
            k.x.attr_some("modifiedDateTime", date(&m.modified)).end();
        }
        k.x.end();
    }
    if !w.links.is_empty() {
        k.x.start("Links");
        for l in &w.links {
            k.x.start("Link").attr("guid", &l.id).attr_some("name", Some(&l.name)).attr("direction", &l.direction);
            k.x.attr_some("color", l.colour.as_deref()).attr("originGUID", &l.origin).attr("targetGUID", &l.target).end();
        }
        k.x.end();
    }
    if !w.sets.is_empty() {
        k.x.start("Sets");
        for s in &w.sets {
            k.x.start("Set").attr("guid", &s.id).attr("name", &s.name);
            k.x.leaf("Description", &s.description);
            for (kind, tag) in [("code", "MemberCode"), ("source", "MemberSource"), ("memo", "MemberNote")] {
                for m in s.members.iter().filter(|m| m.kind == kind) {
                    k.x.start(tag).attr("targetGUID", &m.id).end();
                }
            }
            k.x.end();
        }
        k.x.end();
    }
    if let Some(g) = &w.graphs {
        k.x.raw(g);
    }
    k.x.leaf("Description", &p.description);
    k.note_refs("project");
    k.x.end();
    let mut report = k.report;
    report.origin = origin.into();
    report.sources = w.sources.len();
    report.codes = w.codes.len();
    report.codings = w.codings.len();
    report.memos = w.memos.len();
    report.cases = w.cases.len();
    // Links between memos and themes or other memos have no place in the standard.
    let lost = w.memos.iter().flat_map(|m| &m.links).filter(|l| beyond(l)).count();
    if lost > 0 {
        report.notes.push(format!("{} to a case, theme or memo can only be read by Themeloom. The memos themselves are included for every program.", count(lost, "memo link", "memo links")));
    }
    (k.x.out, report)
}

/// Links between memos and cases, themes or other memos have no place in the standard.
fn beyond(l: &Target) -> bool {
    matches!(l.kind.as_str(), "set" | "case" | "memo")
}

/// Findings as memos, which every program can show. They come back as findings here.
fn as_memos(w: &Whole) -> Vec<Memo> {
    w.findings
        .iter()
        .map(|f| {
            let mine: Vec<&Evidence> = w.evidence.iter().filter(|e| e.finding_id == f.id).collect();
            let mut body = f.reading.trim().to_string();
            for (stance, head) in [("for", "Quotes that support it"), ("against", "Quotes that speak against it")] {
                let list: Vec<&&Evidence> = mine.iter().filter(|e| e.stance == stance && !e.words.is_empty()).collect();
                if !list.is_empty() {
                    body.push_str(&format!("\n\n{head}:"));
                    list.iter().for_each(|e| body.push_str(&format!("\n“{}”", e.words)));
                }
            }
            let codes = f.rests.iter().filter(|t| t.kind == "code").cloned();
            let quotes = mine.iter().filter(|e| e.stance != "aside").map(|e| Target { kind: "selection".into(), id: e.selection_id.clone() });
            Memo {
                id: f.id.clone(),
                title: format!("Finding: {}", f.claim),
                body: body.trim().into(),
                created: f.created.clone(),
                modified: f.modified.clone(),
                created_by: f.created_by.clone(),
                links: codes.chain(quotes).collect(),
            }
        })
        .collect()
}

/// Writes a `.qdpx`. `tick` gets a share from 0 to 1 and returns false to stop.
pub fn write_project(w: &Whole, files: &Path, to: &Path, mut tick: impl FnMut(f32) -> bool) -> Result<Report> {
    let with_findings;
    let w = if w.findings.is_empty() {
        w
    } else {
        with_findings = Whole { memos: w.memos.iter().cloned().chain(as_memos(w)).collect(), ..w.clone() };
        &with_findings
    };
    let part = to.with_extension("qdpx.part");
    let result = write_package(w, files, &part, &mut tick);
    match result {
        Ok(r) => {
            std::fs::rename(&part, to)?;
            Ok(r)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            Err(e)
        }
    }
}

fn write_package(w: &Whole, files: &Path, part: &Path, tick: &mut impl FnMut(f32) -> bool) -> Result<Report> {
    let mut zip = ZipWriter::new(File::create(part)?);
    let deflate = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    // Pictures, sound and film are compressed already.
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored).large_file(true);
    let mut paths = HashMap::new();
    let mut notes = vec![];
    let total = w.sources.len().max(1) as f32;
    for (i, s) in w.sources.iter().enumerate() {
        if !tick(i as f32 / total) {
            return Err(AppError::cancelled());
        }
        if let Some(t) = w.bodies.get(&s.id).and_then(|b| b.text.as_ref()) {
            zip.start_file(format!("sources/{}.txt", s.id), deflate)?;
            zip.write_all(t.as_bytes())?;
        }
        let Some(file) = s.file.as_ref().filter(|_| s.kind != "text") else { continue };
        let from = files.join(file);
        let size = std::fs::metadata(&from).map(|m| m.len()).unwrap_or(0);
        if size == 0 {
            notes.push(format!("The file of “{}” is missing, so only its coding was exported.", s.name));
            continue;
        }
        if size > MAX_FILE {
            notes.push(format!("“{}” is larger than 2 GB, the limit of the standard. Its coding was exported without the file.", s.name));
            continue;
        }
        let ext = file.rsplit('.').next().unwrap_or("bin").to_lowercase();
        // The standard allows only JPEG and PNG pictures.
        if s.kind == "image" && !["jpg", "jpeg", "png"].contains(&ext.as_str()) {
            let name = format!("{}.png", s.id);
            match super::media::to_png(&from) {
                Ok(png) => {
                    zip.start_file(format!("sources/{name}"), stored)?;
                    zip.write_all(&png)?;
                    paths.insert(s.id.clone(), format!("internal://{name}"));
                }
                Err(_) => notes.push(format!("“{}” could not be converted to PNG and was left out.", s.name)),
            }
            continue;
        }
        let name = format!("{}.{ext}", s.id);
        zip.start_file(format!("sources/{name}"), stored)?;
        let mut f = File::open(&from)?;
        let mut buf = vec![0u8; 1 << 20];
        let mut done = 0u64;
        loop {
            let n = f.read(&mut buf)?;
            if n == 0 {
                break;
            }
            zip.write_all(&buf[..n])?;
            done += n as u64;
            if !tick((i as f32 + done as f32 / size as f32) / total) {
                return Err(AppError::cancelled());
            }
        }
        paths.insert(s.id.clone(), format!("internal://{name}"));
    }
    for m in &w.memos {
        zip.start_file(format!("sources/{}.txt", m.id), deflate)?;
        zip.write_all(m.body.as_bytes())?;
    }
    let (xml, mut report) = project_xml(w, &paths, concat!("Themeloom ", env!("CARGO_PKG_VERSION")));
    report.notes.extend(notes);
    zip.start_file("project.qde", deflate.large_file(true))?;
    zip.write_all(xml.as_bytes())?;
    let extra = Extra {
        examples: w.codings.iter().filter(|c| c.example).map(|c| c.id.clone()).collect(),
        codes: w
            .codes
            .iter()
            .map(|c| (c.id.clone(), ExtraCode { definition: c.definition.clone(), use_when: c.use_when.clone(), avoid_when: c.avoid_when.clone(), key: c.key.clone() }))
            .collect(),
        marks: w.bodies.iter().filter(|(_, b)| !b.marks.is_empty()).map(|(k, b)| (k.clone(), b.marks.clone())).collect(),
        originals: w.sources.iter().filter_map(|s| Some((s.id.clone(), s.original_name.clone()?))).collect(),
        sources: w.sources.iter().map(|s| s.id.clone()).collect(),
        memo_links: w.memos.iter().flat_map(|m| m.links.iter().filter(|l| beyond(l)).map(|l| (m.id.clone(), l.clone()))).collect(),
        findings: w.findings.clone(),
        evidence: w.evidence.clone(),
        journal: w.journal.clone(),
        earlier: w.earlier.clone(),
    };
    zip.start_file(EXTRA, deflate)?;
    zip.write_all(serde_json::to_string(&extra).unwrap_or_default().as_bytes())?;
    zip.finish()?.sync_all()?;
    Ok(report)
}

pub fn codebook_xml(w: &Whole) -> String {
    let mut k = writer(w);
    k.x.start("CodeBook").attr("origin", concat!("Themeloom ", env!("CARGO_PKG_VERSION"))).attr("xmlns", CODEBOOK_NS);
    k.codes(false);
    let themes: Vec<_> = w.sets.iter().filter(|s| s.members.iter().any(|m| m.kind == "code")).collect();
    if !themes.is_empty() {
        k.x.start("Sets");
        for s in themes {
            k.x.start("Set").attr("guid", &s.id).attr("name", &s.name);
            k.x.leaf("Description", &s.description);
            for m in s.members.iter().filter(|m| m.kind == "code") {
                k.x.start("MemberCode").attr("guid", &m.id).end();
            }
            k.x.end();
        }
        k.x.end();
    }
    k.x.end();
    k.x.out
}

/// Reads the codes and sets of a `.qdc`.
pub fn read_codebook(path: &Path) -> Result<(Vec<Code>, Vec<Set>)> {
    let bytes = std::fs::read(path)?;
    let xml = decode(&bytes);
    let doc = parse(&xml)?;
    let root = doc.root_element();
    let codes = (root.tag_name().name() == "CodeBook").then(|| kid(root, "Codes")).flatten();
    let codes = codes.ok_or_else(|| AppError::format("This file is not a REFI-QDA codebook.").hint("Choose a .qdc file. For a whole project, use Open REFI-QDA project."))?;
    // The reader wants an archive only for packed files, which a codebook does not have.
    let mut book = Book::default();
    let mut order = 0;
    for n in kids(codes, "Code") {
        book.code(n, None, None, &mut order);
    }
    if let Some(s) = kid(root, "Sets") {
        for (i, n) in kids(s, "Set").enumerate() {
            let members = kids(n, "MemberCode")
                .filter_map(|m| m.attribute("guid").or_else(|| m.attribute("targetGUID")))
                .map(|g| Target { kind: "code".into(), id: clean(g) })
                .filter(|t| book.seen.contains(&t.id))
                .collect();
            book.sets.push(Set {
                id: n.attribute("guid").map_or_else(new_id, clean),
                name: n.attribute("name").unwrap_or("Untitled").into(),
                description: text_of(n, "Description"),
                kind: "theme".into(),
                sort: i as f64,
                members,
            });
        }
    }
    Ok((book.codes, book.sets))
}

fn clean(g: &str) -> String {
    g.trim().trim_matches(['{', '}']).to_lowercase()
}

#[derive(Default)]
struct Book {
    codes: Vec<Code>,
    sets: Vec<Set>,
    seen: HashSet<String>,
}
impl Book {
    fn code(&mut self, n: N, parent: Option<&str>, inherited: Option<&str>, order: &mut usize) {
        let mut id = n.attribute("guid").map_or_else(new_id, clean);
        if uuid::Uuid::parse_str(&id).is_err() || !self.seen.insert(id.clone()) {
            id = new_id();
        }
        let colour = n.attribute("color").and_then(long_colour).or_else(|| inherited.map(str::to_string)).unwrap_or_else(|| DYES[*order % DYES.len()].1.into());
        let (definition, use_when, avoid_when) = split_definition(&text_of(n, "Description"));
        self.codes.push(Code {
            id: id.clone(),
            parent_id: parent.map(str::to_string),
            sort: *order as f64,
            name: n.attribute("name").unwrap_or("Untitled").trim().into(),
            colour: colour.clone(),
            definition,
            use_when,
            avoid_when,
            codable: !matches!(n.attribute("isCodable"), Some("false" | "0")),
            key: None,
            created: now(),
        });
        *order += 1;
        for c in kids(n, "Code") {
            self.code(c, Some(&id), Some(&colour), order);
        }
    }
}
