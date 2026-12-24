// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Reports: one description of the content, written as DOCX, XLSX or CSV.
use super::xml::{Xml, escape};
use crate::error::{AppError, Result};
use std::io::{Cursor, Write};
use std::path::Path;
use zip::write::SimpleFileOptions;

#[derive(Debug, Clone)]
pub enum Cell {
    Text(String),
    Number(f64),
    /// A share from 0 to 1.
    Percent(f64),
    Empty,
}
impl From<&str> for Cell {
    fn from(s: &str) -> Self {
        Self::Text(s.into())
    }
}
impl From<String> for Cell {
    fn from(s: String) -> Self {
        Self::Text(s)
    }
}
impl From<u64> for Cell {
    fn from(n: u64) -> Self {
        Self::Number(n as f64)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Table {
    pub name: String,
    pub head: Vec<String>,
    pub rows: Vec<Vec<Cell>>,
}

#[derive(Debug, Clone)]
pub enum Block {
    Heading(u8, String),
    Para(String),
    /// Small grey text.
    Note(String),
    /// A quote with its source line and the colour of its code.
    Quote { text: String, from: String, colour: String },
    Table(Table),
}

#[derive(Debug, Clone, Default)]
pub struct Report {
    pub title: String,
    pub subtitle: String,
    pub blocks: Vec<Block>,
}

fn number(n: f64) -> String {
    if n.fract() == 0.0 { format!("{n:.0}") } else { format!("{n:.3}") }
}
fn shown(c: &Cell) -> String {
    match c {
        Cell::Text(t) => t.clone(),
        Cell::Number(n) => number(*n),
        Cell::Percent(p) => format!("{:.1}%", p * 100.0),
        Cell::Empty => String::new(),
    }
}

impl Report {
    pub fn tables(&self) -> impl Iterator<Item = &Table> {
        self.blocks.iter().filter_map(|b| if let Block::Table(t) = b { Some(t) } else { None })
    }

    pub fn save(&self, to: &Path) -> Result<()> {
        let kind = to.extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase();
        let bytes = match kind.as_str() {
            "docx" => self.docx()?,
            "xlsx" => self.xlsx()?,
            "csv" => self.csv(),
            _ => return Err(AppError::invalid("Reports can be saved as DOCX, XLSX or CSV.").hint("Choose one of these types in the file window.")),
        };
        // Written beside the target first, so a failure never leaves half a report.
        let part = to.with_extension(format!("{kind}.part"));
        std::fs::write(&part, bytes)?;
        std::fs::rename(&part, to).inspect_err(|_| {
            let _ = std::fs::remove_file(&part);
        })?;
        Ok(())
    }

    /// Several tables follow each other with an empty line between. The mark at the start
    /// makes Excel read the file as UTF-8.
    pub fn csv(&self) -> Vec<u8> {
        let field = |s: &str| {
            // A leading sign would run as a formula in Excel.
            let s = if s.starts_with(['=', '+', '-', '@', '\t']) && s.parse::<f64>().is_err() { format!("'{s}") } else { s.to_string() };
            if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
        };
        let mut out = String::from("\u{feff}");
        for (i, t) in self.tables().enumerate() {
            if i > 0 {
                out.push_str("\r\n");
            }
            out.push_str(&t.head.iter().map(|h| field(h)).collect::<Vec<_>>().join(","));
            out.push_str("\r\n");
            for r in &t.rows {
                let row = r.iter().map(|c| match c {
                    Cell::Percent(p) => format!("{p:.4}"),
                    Cell::Number(n) if n.fract() != 0.0 => format!("{n:.4}"),
                    c => field(&shown(c)),
                });
                out.push_str(&row.collect::<Vec<_>>().join(","));
                out.push_str("\r\n");
            }
        }
        out.into_bytes()
    }

    pub fn xlsx(&self) -> Result<Vec<u8>> {
        use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Workbook};
        let bad = |e| AppError::new(crate::error::Kind::File, "The spreadsheet could not be created.").hint("Try CSV instead.").detail(e);
        let mut book = Workbook::new();
        let head = Format::new().set_bold().set_background_color(Color::RGB(0xE6E2D6)).set_border_bottom(FormatBorder::Thin).set_text_wrap().set_align(FormatAlign::Top);
        let wrap = Format::new().set_text_wrap().set_align(FormatAlign::Top);
        let percent = Format::new().set_num_format("0.0%").set_align(FormatAlign::Top);
        let mut used: Vec<String> = vec![];
        for t in self.tables() {
            let mut name: String = t.name.chars().filter(|c| !"[]:*?/\\'".contains(*c)).take(28).collect();
            if name.trim().is_empty() {
                name = "Sheet".into();
            }
            let base = name.clone();
            let mut n = 2;
            while used.contains(&name.to_lowercase()) {
                name = format!("{base} {n}");
                n += 1;
            }
            used.push(name.to_lowercase());
            let sheet = book.add_worksheet();
            sheet.set_name(&name).map_err(bad)?;
            for (c, h) in t.head.iter().enumerate() {
                let c = c as u16;
                sheet.write_string_with_format(0, c, h, &head).map_err(bad)?;
                let widest = t.rows.iter().take(300).filter_map(|r| r.get(c as usize)).map(|x| shown(x).chars().count()).chain([h.chars().count()]).max().unwrap_or(8);
                sheet.set_column_width(c, (widest as f64 + 2.0).clamp(8.0, 70.0)).map_err(bad)?;
            }
            for (r, row) in t.rows.iter().enumerate() {
                let r = r as u32 + 1;
                for (c, cell) in row.iter().enumerate() {
                    let c = c as u16;
                    match cell {
                        // 32,767 characters is the limit of a cell.
                        Cell::Text(s) => sheet.write_string_with_format(r, c, s.chars().take(32_000).collect::<String>(), &wrap).map(|_| ()),
                        Cell::Number(n) => sheet.write_number_with_format(r, c, *n, &wrap).map(|_| ()),
                        Cell::Percent(p) => sheet.write_number_with_format(r, c, *p, &percent).map(|_| ()),
                        Cell::Empty => Ok(()),
                    }
                    .map_err(bad)?;
                }
            }
            sheet.set_freeze_panes(1, 0).map_err(bad)?;
            if !t.rows.is_empty() && !t.head.is_empty() {
                sheet.autofilter(0, 0, t.rows.len() as u32, t.head.len() as u16 - 1).map_err(bad)?;
            }
        }
        if used.is_empty() {
            book.add_worksheet();
        }
        book.save_to_buffer().map_err(bad)
    }

    pub fn docx(&self) -> Result<Vec<u8>> {
        let mut x = Xml::new();
        x.start("w:document").attr("xmlns:w", "http://schemas.openxmlformats.org/wordprocessingml/2006/main").start("w:body");
        para(&mut x, "Title", &self.title, None);
        if !self.subtitle.is_empty() {
            para(&mut x, "Subtitle", &self.subtitle, None);
        }
        for b in &self.blocks {
            match b {
                Block::Heading(n, t) => para(&mut x, ["Heading1", "Heading2", "Heading3"][usize::from(*n).clamp(1, 3) - 1], t, None),
                Block::Para(t) => t.split("\n\n").for_each(|p| para(&mut x, "Normal", p, None)),
                Block::Note(t) => para(&mut x, "Small", t, None),
                Block::Quote { text, from, colour } => {
                    para(&mut x, "Quote", text, Some(colour));
                    para(&mut x, "QuoteSource", from, Some(colour));
                }
                Block::Table(t) => table(&mut x, t),
            }
        }
        x.start("w:sectPr");
        x.start("w:pgSz").attr("w:w", "11906").attr("w:h", "16838").end();
        x.start("w:pgMar").attr("w:top", "1304").attr("w:right", "1247").attr("w:bottom", "1304").attr("w:left", "1247").attr("w:header", "708").attr("w:footer", "708").attr("w:gutter", "0").end();
        x.end().end().end();
        let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
        let o = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let core = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>{}</dc:title></cp:coreProperties>"#,
            escape(&self.title, false)
        );
        for (name, body) in [
            ("[Content_Types].xml", TYPES),
            ("_rels/.rels", RELS),
            ("word/_rels/document.xml.rels", DOC_RELS),
            ("word/styles.xml", STYLES),
            ("docProps/core.xml", core.as_str()),
            ("word/document.xml", x.out.as_str()),
        ] {
            z.start_file(name, o)?;
            z.write_all(body.as_bytes())?;
        }
        Ok(z.finish()?.into_inner())
    }
}

/// Text with line breaks kept.
fn run(x: &mut Xml, text: &str) {
    x.start("w:r");
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            x.start("w:br").end();
        }
        for (j, part) in line.split('\t').enumerate() {
            if j > 0 {
                x.start("w:tab").end();
            }
            x.start("w:t").attr("xml:space", "preserve").text(part).end();
        }
    }
    x.end();
}

fn para(x: &mut Xml, style: &str, text: &str, colour: Option<&String>) {
    x.start("w:p").start("w:pPr").start("w:pStyle").attr("w:val", style).end();
    if let Some(c) = colour {
        x.start("w:pBdr").start("w:left").attr("w:val", "single").attr("w:sz", "18").attr("w:space", "10").attr("w:color", c.trim_start_matches('#')).end().end();
    }
    x.end();
    run(x, text);
    x.end();
}

fn table(x: &mut Xml, t: &Table) {
    x.start("w:tbl").start("w:tblPr");
    x.start("w:tblStyle").attr("w:val", "Report").end();
    x.start("w:tblW").attr("w:w", "5000").attr("w:type", "pct").end();
    x.start("w:tblLook").attr("w:firstRow", "1").end().end();
    x.start("w:tblGrid");
    for _ in &t.head {
        x.start("w:gridCol").end();
    }
    x.end();
    let mut row = |cells: Vec<String>, head: bool, right: Vec<bool>| {
        x.start("w:tr");
        x.start("w:trPr").start("w:cantSplit").end();
        if head {
            x.start("w:tblHeader").end();
        }
        x.end();
        for (c, r) in cells.iter().zip(right) {
            x.start("w:tc").start("w:p").start("w:pPr").start("w:pStyle").attr("w:val", if head { "TableHead" } else { "TableText" }).end();
            if r {
                x.start("w:jc").attr("w:val", "right").end();
            }
            x.end();
            run(x, c);
            x.end().end();
        }
        x.end();
    };
    let numeric: Vec<bool> = (0..t.head.len()).map(|i| t.rows.iter().any(|r| matches!(r.get(i), Some(Cell::Number(_) | Cell::Percent(_))))).collect();
    row(t.head.clone(), true, numeric.clone());
    for r in &t.rows {
        row(r.iter().map(shown).collect(), false, numeric.clone());
    }
    x.end();
    x.start("w:p").end();
}

const TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/></Types>"#;
const RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/></Relationships>"#;
const DOC_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#;
const STYLES: &str = r##"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Georgia" w:hAnsi="Georgia" w:cs="Georgia" w:eastAsia="Georgia"/><w:sz w:val="21"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="120" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>
<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>
<w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:after="60"/></w:pPr><w:rPr><w:sz w:val="40"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Subtitle"><w:name w:val="Subtitle"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:after="360"/></w:pPr><w:rPr><w:color w:val="6B675E"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="360" w:after="100"/><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:b/><w:sz w:val="30"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="280" w:after="80"/><w:outlineLvl w:val="1"/></w:pPr><w:rPr><w:b/><w:sz w:val="25"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Heading3"><w:name w:val="heading 3"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="200" w:after="60"/><w:outlineLvl w:val="2"/></w:pPr><w:rPr><w:b/><w:sz w:val="22"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Small"><w:name w:val="Small"/><w:basedOn w:val="Normal"/><w:rPr><w:color w:val="6B675E"/><w:sz w:val="18"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Quote"><w:name w:val="Quote"/><w:basedOn w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:after="0"/><w:ind w:left="284"/></w:pPr></w:style>
<w:style w:type="paragraph" w:styleId="QuoteSource"><w:name w:val="Quote Source"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:after="200"/><w:ind w:left="284"/></w:pPr><w:rPr><w:color w:val="6B675E"/><w:sz w:val="18"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="TableHead"><w:name w:val="Table Head"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:before="40" w:after="40" w:line="240" w:lineRule="auto"/></w:pPr><w:rPr><w:b/><w:sz w:val="18"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="TableText"><w:name w:val="Table Text"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:before="40" w:after="40" w:line="240" w:lineRule="auto"/></w:pPr><w:rPr><w:sz w:val="18"/></w:rPr></w:style>
<w:style w:type="table" w:styleId="Report"><w:name w:val="Report"/><w:tblPr><w:tblBorders><w:top w:val="single" w:sz="8" w:color="4A4740"/><w:bottom w:val="single" w:sz="8" w:color="4A4740"/><w:insideH w:val="single" w:sz="4" w:color="CFCABD"/></w:tblBorders><w:tblCellMar><w:left w:w="80" w:type="dxa"/><w:right w:w="80" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style></w:styles>"##;

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Report {
        Report {
            title: "Codes & <quotes>".into(),
            subtitle: String::new(),
            blocks: vec![
                Block::Heading(1, "One".into()),
                Block::Quote { text: "a\nb \"c\"".into(), from: "Ana, line 3".into(), colour: "#a8402f".into() },
                Block::Table(Table { name: "A/B".into(), head: vec!["Name".into(), "n".into()], rows: vec![vec!["x, \"y\"".into(), 4u64.into()], vec!["=1+1".into(), Cell::Percent(0.5)]] }),
            ],
        }
    }

    #[test]
    fn csv_quotes_and_disarms_formulas() {
        let s = String::from_utf8(sample().csv()).unwrap();
        assert_eq!(s, "\u{feff}Name,n\r\n\"x, \"\"y\"\"\",4\r\n'=1+1,0.5000\r\n");
    }

    #[test]
    fn docx_reads_back() {
        let r = super::super::readers::docx::read(&sample().docx().unwrap()).unwrap();
        assert!(r.text.starts_with("Codes & <quotes>\nOne\na\nb \"c\"\nAna, line 3\nName\tn\nx, \"y\"\t4"), "{}", r.text);
        assert!(r.marks.iter().any(|m| m.kind == "heading"));
    }

    #[test]
    fn xlsx_is_a_package() {
        assert!(sample().xlsx().unwrap().starts_with(b"PK"));
    }
}
