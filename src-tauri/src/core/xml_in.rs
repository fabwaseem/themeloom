// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Reads XML from files of strangers. The parser calls itself for every level, so a file
//! with thousands of levels would end the app. Such files are refused before it starts.
use crate::error::{AppError, Result};
use roxmltree::{Document, ParsingOptions};

/// Real projects and documents stay far below this.
const DEEPEST: usize = 200;

fn after(b: &[u8], from: usize, end: &[u8]) -> usize {
    b[from..].windows(end.len()).position(|w| w == end).map_or(b.len(), |i| from + i + end.len())
}

fn too_deep(xml: &str) -> bool {
    let b = xml.as_bytes();
    let (mut i, mut depth) = (0, 0usize);
    while let Some(n) = b[i..].iter().position(|c| *c == b'<') {
        i += n;
        let rest = &b[i..];
        i = if rest.starts_with(b"<!--") {
            after(b, i + 4, b"-->")
        } else if rest.starts_with(b"<![CDATA[") {
            after(b, i, b"]]>")
        } else if rest.starts_with(b"<?") {
            after(b, i, b"?>")
        } else if rest.starts_with(b"</") {
            depth = depth.saturating_sub(1);
            after(b, i, b">")
        } else {
            // A tag ends at the first ">" outside quotes.
            let mut quote = None;
            let mut j = i + 1;
            while j < b.len() {
                match (quote, b[j]) {
                    (Some(q), c) if q == c => quote = None,
                    (None, c @ (b'"' | b'\'')) => quote = Some(c),
                    (None, b'>') => break,
                    _ => {}
                }
                j += 1;
            }
            if b[j - 1] != b'/' {
                depth += 1;
            }
            (j + 1).min(b.len())
        };
        if depth > DEEPEST {
            return true;
        }
    }
    false
}

pub fn parse(xml: &str) -> Result<Document<'_>> {
    if too_deep(xml) {
        return Err(AppError::format("The file has too many levels inside each other to be a real document."));
    }
    Document::parse_with_options(xml, ParsingOptions { allow_dtd: false, nodes_limit: u32::MAX, ..Default::default() })
        .map_err(|e| AppError::format("A part of the file is not valid XML.").detail(e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_levels_and_nothing_else() {
        let nest = |n: usize| format!("{}{}", "<a b='>\"/'>".repeat(n), "</a>".repeat(n));
        assert!(parse(&nest(DEEPEST)).is_ok());
        assert!(parse(&nest(DEEPEST + 1)).is_err());
        let flat = format!("<a>{}</a>", "<b/><!-- <c> --><![CDATA[<d>]]><e x=\"/\">1</e>".repeat(1000));
        assert!(parse(&flat).is_ok());
        for broken in ["<", "<a", "<a b='", "<!--", "</", "<![CDATA[", "<?", ""] {
            assert!(parse(broken).is_err(), "{broken}");
        }
    }
}
