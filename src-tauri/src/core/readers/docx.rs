// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Word documents: paragraphs, tabs, breaks, tables, notes, bold, italic and headings.
use super::{Builder, Rich};
use crate::core::xml_in::parse;
use crate::error::{AppError, Result};
use roxmltree::Node;
use std::collections::HashSet;
use std::io::{Cursor, Read};
use zip::ZipArchive;

const LIMIT: u64 = 512 << 20;

fn bad() -> AppError {
    AppError::format("This Word document could not be read.").hint("Open it in Word and save it again as .docx. Old .doc files must be saved as .docx first.")
}

struct Ctx<'a> {
    out: Builder,
    headings: &'a HashSet<String>,
    notes: Vec<(String, String)>,
}

pub fn read(bytes: &[u8]) -> Result<Rich> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|e| bad().detail(e))?;
    let mut part = |name: &str| -> Option<String> {
        let mut s = String::new();
        zip.by_name(name).ok()?.take(LIMIT).read_to_string(&mut s).ok()?;
        Some(s)
    };
    let main = part("word/document.xml").ok_or_else(bad)?;
    let styles = part("word/styles.xml").unwrap_or_default();
    let foot = part("word/footnotes.xml").unwrap_or_default();
    let end = part("word/endnotes.xml").unwrap_or_default();

    let mut headings = HashSet::new();
    if let Ok(d) = parse(&styles) {
        for s in d.descendants().filter(|n| n.tag_name().name() == "style") {
            let name = child(s, "name").and_then(val).unwrap_or_default().to_lowercase();
            if name.starts_with("heading") || name == "title" {
                headings.extend(attr(s, "styleId").map(str::to_string));
            }
        }
    }
    let mut notes = vec![];
    for (kind, xml) in [("footnote", &foot), ("endnote", &end)] {
        let Ok(d) = parse(xml) else { continue };
        for n in d.descendants().filter(|n| n.tag_name().name() == kind && attr(*n, "type").is_none()) {
            let mut c = Ctx { out: Builder::default(), headings: &headings, notes: vec![] };
            blocks(n, &mut c);
            if let Some(id) = attr(n, "id") {
                notes.push((format!("{kind}{id}"), c.out.finish().text.trim().to_string()));
            }
        }
    }
    let doc = parse(&main).map_err(|e| bad().detail(e.message))?;
    let body = doc.descendants().find(|n| n.tag_name().name() == "body").ok_or_else(bad)?;
    let mut c = Ctx { out: Builder::default(), headings: &headings, notes };
    blocks(body, &mut c);
    Ok(c.out.finish())
}

fn attr<'a>(n: Node<'a, '_>, name: &str) -> Option<&'a str> {
    n.attributes().find(|a| a.name() == name).map(|a| a.value())
}
fn val<'a>(n: Node<'a, '_>) -> Option<&'a str> {
    attr(n, "val")
}
fn child<'a, 'i>(n: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    n.children().find(|c| c.tag_name().name() == name)
}

fn blocks(n: Node, c: &mut Ctx) {
    for b in n.children() {
        match b.tag_name().name() {
            "p" => {
                paragraph(b, c);
                c.out.push('\n');
            }
            "tbl" => {
                for row in b.children().filter(|r| r.tag_name().name() == "tr") {
                    let mut first = true;
                    for cell in row.children().filter(|r| r.tag_name().name() == "tc") {
                        if !std::mem::take(&mut first) {
                            c.out.push('\t');
                        }
                        let at = c.out.text.len();
                        blocks(cell, c);
                        // The last paragraph of a cell ends with the cell, not with a new line.
                        if c.out.text.len() > at && c.out.ends_with("\n") {
                            c.out.text.pop();
                            c.out.len -= 1;
                        }
                    }
                    c.out.push('\n');
                }
            }
            "sdt" => {
                if let Some(x) = child(b, "sdtContent") {
                    blocks(x, c);
                }
            }
            "customXml" | "ins" | "moveTo" => blocks(b, c),
            _ => {}
        }
    }
}

fn paragraph(p: Node, c: &mut Ctx) {
    let props = child(p, "pPr");
    let heading = props.and_then(|x| child(x, "pStyle")).and_then(val).is_some_and(|s| c.headings.contains(s))
        || props.is_some_and(|x| child(x, "outlineLvl").and_then(val).is_some_and(|v| v != "9"));
    c.out.set("heading", heading);
    if props.is_some_and(|x| child(x, "numPr").is_some()) && !heading {
        c.out.str("• ");
    }
    runs(p, c);
    c.out.set("heading", false);
}

fn runs(n: Node, c: &mut Ctx) {
    for r in n.children() {
        match r.tag_name().name() {
            "r" => run(r, c),
            // Deleted text and moved-away copies are not part of the document.
            "del" | "moveFrom" | "pPr" => {}
            "sdt" => {
                if let Some(x) = child(r, "sdtContent") {
                    runs(x, c);
                }
            }
            "hyperlink" | "ins" | "moveTo" | "smartTag" | "customXml" | "fldSimple" => runs(r, c),
            _ => {}
        }
    }
}

fn run(r: Node, c: &mut Ctx) {
    let props = child(r, "rPr");
    let on = |name: &str| props.and_then(|p| child(p, name)).is_some_and(|x| !matches!(val(x), Some("0" | "false" | "none" | "off")));
    c.out.set("bold", on("b"));
    c.out.set("italic", on("i"));
    c.out.set("underline", on("u"));
    for t in r.children() {
        match t.tag_name().name() {
            "t" => c.out.str(t.text().unwrap_or_default()),
            "tab" => c.out.push('\t'),
            "br" | "cr" => c.out.push('\n'),
            "noBreakHyphen" => c.out.push('\u{2011}'),
            "sym" => {
                if let Some(ch) = attr(t, "char").and_then(|h| u32::from_str_radix(h, 16).ok()).and_then(char::from_u32) {
                    c.out.push(ch);
                }
            }
            name @ ("footnoteReference" | "endnoteReference") => {
                let key = format!("{}{}", name.trim_end_matches("Reference"), attr(t, "id").unwrap_or_default());
                if let Some(n) = c.notes.iter().find(|n| n.0 == key).map(|n| n.1.clone()).filter(|n| !n.is_empty()) {
                    c.out.str(&format!(" [Note: {n}]"));
                }
            }
            // Word stores a second copy of drawings for old versions; text boxes are read once.
            "AlternateContent" => {
                if let Some(x) = child(t, "Choice") {
                    boxes(x, c);
                }
            }
            "drawing" | "pict" => boxes(t, c),
            _ => {}
        }
    }
    for k in ["bold", "italic", "underline"] {
        c.out.set(k, false);
    }
}

fn boxes(n: Node, c: &mut Ctx) {
    if let Some(b) = n.descendants().find(|d| d.tag_name().name() == "txbxContent") {
        c.out.push('\n');
        blocks(b, c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn docx(body: &str, extra: &[(&str, &str)]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("word/document.xml", o).unwrap();
        write!(z, r#"<w:document xmlns:w="w"><w:body>{body}</w:body></w:document>"#).unwrap();
        for (n, x) in extra {
            z.start_file(*n, o).unwrap();
            z.write_all(x.as_bytes()).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    #[test]
    fn reads_structure_and_marks() {
        let b = docx(
            r#"<w:p><w:pPr><w:pStyle w:val="H1"/></w:pPr><w:r><w:t>Interview 😀</w:t></w:r></w:p>
               <w:p><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve">Ana: </w:t></w:r><w:del><w:r><w:t>gone</w:t></w:r></w:del>
               <w:r><w:t>I stay</w:t><w:tab/><w:t>here</w:t></w:r><w:r><w:footnoteReference w:id="2"/></w:r></w:p>
               <w:tbl><w:tr><w:tc><w:p><w:r><w:t>a</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>b</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p/>"#,
            &[
                ("word/styles.xml", r#"<w:styles xmlns:w="w"><w:style w:styleId="H1"><w:name w:val="heading 1"/></w:style></w:styles>"#),
                ("word/footnotes.xml", r#"<w:footnotes xmlns:w="w"><w:footnote w:id="2"><w:p><w:r><w:t>laughs</w:t></w:r></w:p></w:footnote></w:footnotes>"#),
            ],
        );
        let r = read(&b).unwrap();
        assert_eq!(r.text, "Interview 😀\nAna: I stay\there [Note: laughs]\na\tb");
        let part = |k: &str| {
            let m = r.marks.iter().find(|m| m.kind == k).unwrap();
            r.text.chars().skip(m.start as usize).take((m.end - m.start) as usize).collect::<String>()
        };
        assert_eq!(part("heading"), "Interview 😀");
        assert_eq!(part("bold"), "Ana: ");
    }

    #[test]
    fn damaged_files_are_refused() {
        assert!(read(b"not a zip").is_err());
        assert!(read(&docx("<w:p>", &[])).is_err());
    }
}
