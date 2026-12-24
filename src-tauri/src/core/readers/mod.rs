// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Turns files into plain text with the bold and heading stretches found in them.
pub mod docx;
pub mod pdf;
pub mod rtf;

use super::anchor::Normalised;
use super::model::{Mark, Sync};
use crate::error::{AppError, Result};

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Rich {
    pub text: String,
    pub marks: Vec<Mark>,
    pub sync: Vec<Sync>,
}

/// Builds text and marks together, so positions cannot drift.
#[derive(Default)]
pub struct Builder {
    pub text: String,
    pub len: i64,
    marks: Vec<Mark>,
    open: Vec<(&'static str, i64)>,
}

impl Builder {
    pub fn push(&mut self, c: char) {
        match c {
            '\r' | '\0' | '\u{feff}' => {}
            c => {
                self.text.push(c);
                self.len += 1;
            }
        }
    }
    pub fn str(&mut self, s: &str) {
        s.chars().for_each(|c| self.push(c));
    }
    pub fn set(&mut self, kind: &'static str, on: bool) {
        match (self.open.iter().position(|o| o.0 == kind), on) {
            (None, true) => self.open.push((kind, self.len)),
            (Some(i), false) => {
                let (_, start) = self.open.remove(i);
                if self.len > start {
                    self.marks.push(Mark { start, end: self.len, kind: kind.into() });
                }
            }
            _ => {}
        }
    }
    pub fn ends_with(&self, s: &str) -> bool {
        self.text.ends_with(s)
    }
    /// Drops empty lines at the end and joins neighbouring marks.
    pub fn finish(mut self) -> Rich {
        for kind in ["bold", "italic", "underline", "heading"] {
            self.set(kind, false);
        }
        let kept = self.text.trim_end_matches(['\n', ' ', '\t']).chars().count() as i64;
        let text: String = self.text.chars().take(kept as usize).collect();
        self.marks.sort_by(|a, b| (&a.kind, a.start).cmp(&(&b.kind, b.start)));
        let mut marks: Vec<Mark> = vec![];
        for mut m in self.marks {
            m.end = m.end.min(kept);
            if m.start >= m.end {
                continue;
            }
            match marks.last_mut().filter(|l| l.kind == m.kind && l.end >= m.start) {
                Some(l) => l.end = l.end.max(m.end),
                None => marks.push(m),
            }
        }
        marks.sort_by_key(|m| (m.start, m.end));
        Rich { text, marks, sync: vec![] }
    }
}

/// Plain text in any common encoding. Returns the encoding's name for the import report.
pub fn plain(bytes: &[u8]) -> Result<(String, &'static str)> {
    let (enc, skip) = match encoding_rs::Encoding::for_bom(bytes) {
        Some(x) => x,
        None if std::str::from_utf8(bytes).is_ok() => (encoding_rs::UTF_8, 0),
        None => {
            // Two-byte text without a mark has a zero in nearly every other place.
            let zeros = |odd: usize| bytes.iter().skip(odd).step_by(2).take(2000).filter(|b| **b == 0).count();
            let half = bytes.len().min(4000) / 2;
            if half > 1 && zeros(1) * 10 > half * 6 {
                (encoding_rs::UTF_16LE, 0)
            } else if half > 1 && zeros(0) * 10 > half * 6 {
                (encoding_rs::UTF_16BE, 0)
            } else {
                let mut d = chardetng::EncodingDetector::new(chardetng::Iso2022JpDetection::Deny);
                d.feed(bytes, true);
                (d.guess(None, chardetng::Utf8Detection::Allow), 0)
            }
        }
    };
    let (text, _) = enc.decode_without_bom_handling(&bytes[skip..]);
    let odd = text.chars().take(4000).filter(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t' | '\u{c}')).count();
    if odd * 20 > text.chars().take(4000).count().max(1) {
        return Err(AppError::format("This file does not contain readable text.").hint("Open it in its own program and save it as DOCX, PDF or TXT."));
    }
    Ok((Normalised::new(&text).text, enc.name()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_common_encodings() {
        assert_eq!(plain("Zoë\r\nsaid 😀".as_bytes()).unwrap().0, "Zoë\nsaid 😀");
        assert_eq!(plain(b"\xef\xbb\xbfhi").unwrap().0, "hi");
        let utf16: Vec<u8> = "Grüße aus Köln, sagte sie".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(plain(&utf16).unwrap().0, "Grüße aus Köln, sagte sie");
        assert_eq!(plain(b"It\x92s a caf\xe9, she said \x93really\x94.").unwrap().0, "It’s a café, she said “really”.");
        assert!(plain(&[1u8, 2, 3, 4, 5, 6, 7, 1, 2, 3, 200]).is_err());
        assert_eq!(plain(b"").unwrap().0, "");
    }
}
