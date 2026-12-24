// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! A small XML writer. It indents nothing, because REFI-QDA text may hold spaces that count.
use std::fmt::Write;

/// XML 1.0 forbids most control characters even when escaped.
fn allowed(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r') || (c >= ' ' && c != '\u{fffe}' && c != '\u{ffff}')
}

pub fn escape(s: &str, attribute: bool) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars().filter(|c| allowed(*c)) {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attribute => out.push_str("&quot;"),
            '\n' if attribute => out.push_str("&#10;"),
            '\t' if attribute => out.push_str("&#9;"),
            '\r' => out.push_str("&#13;"),
            c => out.push(c),
        }
    }
    out
}

#[derive(Default)]
pub struct Xml {
    pub out: String,
    open: Vec<&'static str>,
    /// The start tag has not been closed with `>` yet.
    pending: bool,
}

impl Xml {
    pub fn new() -> Self {
        Self { out: "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n".into(), ..Default::default() }
    }
    fn settle(&mut self) {
        if self.pending {
            self.out.push('>');
            self.pending = false;
        }
    }
    pub fn start(&mut self, tag: &'static str) -> &mut Self {
        self.settle();
        let _ = write!(self.out, "<{tag}");
        self.open.push(tag);
        self.pending = true;
        self
    }
    pub fn attr(&mut self, name: &str, value: &str) -> &mut Self {
        let _ = write!(self.out, " {name}=\"{}\"", escape(value, true));
        self
    }
    pub fn attr_some(&mut self, name: &str, value: Option<&str>) -> &mut Self {
        if let Some(v) = value.filter(|v| !v.is_empty()) {
            self.attr(name, v);
        }
        self
    }
    pub fn text(&mut self, s: &str) -> &mut Self {
        self.settle();
        self.out.push_str(&escape(s, false));
        self
    }
    pub fn raw(&mut self, s: &str) -> &mut Self {
        self.settle();
        self.out.push_str(s);
        self
    }
    pub fn end(&mut self) -> &mut Self {
        if let Some(tag) = self.open.pop() {
            if self.pending {
                self.out.push_str("/>");
                self.pending = false;
            } else {
                let _ = write!(self.out, "</{tag}>");
            }
        }
        self
    }
    /// `<tag>text</tag>`, or nothing when the text is empty.
    pub fn leaf(&mut self, tag: &'static str, text: &str) -> &mut Self {
        if !text.is_empty() {
            self.start(tag).text(text).end();
        }
        self
    }
    pub fn len(&self) -> usize {
        self.out.len()
    }
    pub fn is_empty(&self) -> bool {
        self.out.is_empty()
    }
}
