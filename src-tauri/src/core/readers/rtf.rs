// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! RTF as Word, WordPad and transcription services write it.
use super::{Builder, Rich};
use crate::error::{AppError, Result};
use encoding_rs::Encoding;
use std::collections::HashMap;

#[derive(Clone)]
struct State {
    skip: bool,
    bold: bool,
    italic: bool,
    underline: bool,
    hidden: bool,
    /// How many stand-in characters follow each `\u`.
    uc: usize,
    font: i32,
    /// Inside the font table: names are not text.
    fonts: bool,
}

/// Groups that hold no document text.
const SKIP: [&str; 24] = [
    "colortbl", "stylesheet", "info", "pict", "header", "headerl", "headerr", "headerf", "footer", "footerl", "footerr", "footerf",
    "listtable", "listoverridetable", "rsidtbl", "generator", "themedata", "datastore", "latentstyles", "xmlnstbl", "fldinst", "object",
    "filetbl", "nonshppict",
];

fn charset(n: i32) -> Option<&'static Encoding> {
    Some(match n {
        0 | 1 => encoding_rs::WINDOWS_1252,
        128 => encoding_rs::SHIFT_JIS,
        129 => encoding_rs::EUC_KR,
        134 => encoding_rs::GBK,
        136 => encoding_rs::BIG5,
        161 => encoding_rs::WINDOWS_1253,
        162 => encoding_rs::WINDOWS_1254,
        163 => encoding_rs::WINDOWS_1258,
        177 => encoding_rs::WINDOWS_1255,
        178 => encoding_rs::WINDOWS_1256,
        186 => encoding_rs::WINDOWS_1257,
        204 => encoding_rs::WINDOWS_1251,
        222 => encoding_rs::WINDOWS_874,
        238 => encoding_rs::WINDOWS_1250,
        _ => return None,
    })
}
fn codepage(n: i32) -> Option<&'static Encoding> {
    match n {
        932 => Some(encoding_rs::SHIFT_JIS),
        936 => Some(encoding_rs::GBK),
        949 => Some(encoding_rs::EUC_KR),
        950 => Some(encoding_rs::BIG5),
        10000 => Some(encoding_rs::MACINTOSH),
        65001 => Some(encoding_rs::UTF_8),
        n => Encoding::for_label(format!("windows-{n}").as_bytes()),
    }
}

struct Rtf {
    out: Builder,
    bytes: Vec<u8>,
    high: Option<u16>,
    base: &'static Encoding,
    font_enc: HashMap<i32, &'static Encoding>,
}

impl Rtf {
    fn flush(&mut self, s: &State) {
        if self.bytes.is_empty() {
            return;
        }
        let enc = self.font_enc.get(&s.font).copied().unwrap_or(self.base);
        let text = enc.decode_without_bom_handling(&self.bytes).0.into_owned();
        self.bytes.clear();
        self.put(s, &text);
    }
    fn put(&mut self, s: &State, text: &str) {
        if s.skip || s.hidden || s.fonts {
            return;
        }
        self.out.set("bold", s.bold);
        self.out.set("italic", s.italic);
        self.out.set("underline", s.underline);
        self.out.str(text);
    }
}

pub fn read(b: &[u8]) -> Result<Rich> {
    if !b.starts_with(b"{\\rtf") {
        return Err(AppError::format("This file is not RTF.").hint("Open it in Word and save it as RTF or DOCX."));
    }
    let mut r = Rtf { out: Builder::default(), bytes: vec![], high: None, base: encoding_rs::WINDOWS_1252, font_enc: HashMap::new() };
    let mut s = State { skip: false, bold: false, italic: false, underline: false, hidden: false, uc: 1, font: 0, fonts: false };
    let mut stack: Vec<State> = vec![];
    let mut i = 0;
    // Stand-in characters still to be dropped after a `\u`.
    let mut drop = 0usize;
    while i < b.len() {
        match b[i] {
            b'{' => {
                r.flush(&s);
                drop = 0;
                stack.push(s.clone());
                i += 1;
            }
            b'}' => {
                r.flush(&s);
                drop = 0;
                if let Some(p) = stack.pop() {
                    s = p;
                }
                i += 1;
                if stack.is_empty() {
                    break;
                }
            }
            b'\\' => {
                i += 1;
                let Some(&c) = b.get(i) else { break };
                if c.is_ascii_alphabetic() {
                    let from = i;
                    while b.get(i).is_some_and(u8::is_ascii_alphabetic) {
                        i += 1;
                    }
                    let word = std::str::from_utf8(&b[from..i]).unwrap_or_default();
                    let num = i;
                    if b.get(i) == Some(&b'-') {
                        i += 1;
                    }
                    while b.get(i).is_some_and(u8::is_ascii_digit) {
                        i += 1;
                    }
                    let n: Option<i32> = std::str::from_utf8(&b[num..i]).ok().and_then(|t| t.parse().ok());
                    if b.get(i) == Some(&b' ') {
                        i += 1;
                    }
                    if word == "bin" {
                        i += n.unwrap_or(0).max(0) as usize;
                        continue;
                    }
                    if word != "u" {
                        r.flush(&s);
                    }
                    control(word, n, &mut r, &mut s, &mut drop);
                } else {
                    i += 1;
                    match c {
                        b'\'' => {
                            let v = b.get(i..i + 2).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
                            i += 2;
                            if drop > 0 {
                                drop -= 1;
                            } else if let Some(v) = v {
                                r.bytes.push(v);
                            }
                        }
                        b'*' => s.skip = true,
                        b'~' => {
                            r.flush(&s);
                            r.put(&s, "\u{a0}");
                        }
                        b'_' => {
                            r.flush(&s);
                            r.put(&s, "\u{2011}");
                        }
                        b'\n' | b'\r' => {
                            r.flush(&s);
                            r.put(&s, "\n");
                        }
                        b'\\' | b'{' | b'}' => {
                            if drop > 0 {
                                drop -= 1;
                            } else {
                                r.bytes.push(c);
                            }
                        }
                        _ => {}
                    }
                }
            }
            b'\r' | b'\n' => i += 1,
            c => {
                if drop > 0 {
                    drop -= 1;
                } else {
                    r.bytes.push(c);
                }
                i += 1;
            }
        }
    }
    r.flush(&s);
    Ok(r.out.finish())
}

fn control(word: &str, n: Option<i32>, r: &mut Rtf, s: &mut State, drop: &mut usize) {
    let on = n != Some(0);
    *drop = 0;
    match word {
        "u" => {
            r.flush(s);
            let unit = n.unwrap_or(0) as u16;
            let c = match (r.high.take(), unit) {
                (_, 0xD800..=0xDBFF) => {
                    r.high = Some(unit);
                    None
                }
                (Some(h), 0xDC00..=0xDFFF) => char::decode_utf16([h, unit]).next().and_then(|c| c.ok()),
                (_, u) => char::from_u32(u32::from(u)),
            };
            if let Some(c) = c {
                r.put(s, c.encode_utf8(&mut [0; 4]));
            }
            *drop = s.uc;
        }
        "uc" => s.uc = n.unwrap_or(1).clamp(0, 16) as usize,
        "ansicpg" => {
            if let Some(e) = n.and_then(codepage) {
                r.base = e;
            }
        }
        "mac" => r.base = encoding_rs::MACINTOSH,
        "fonttbl" => s.fonts = true,
        "f" => s.font = n.unwrap_or(0),
        "fcharset" if s.fonts => {
            if let Some(e) = n.and_then(charset).filter(|_| n != Some(0) && n != Some(1)) {
                r.font_enc.insert(s.font, e);
            }
        }
        "b" => s.bold = on,
        "i" => s.italic = on,
        "ul" => s.underline = on,
        "ulnone" => s.underline = false,
        "v" => s.hidden = on,
        "plain" => (s.bold, s.italic, s.underline, s.hidden) = (false, false, false, false),
        "par" | "line" | "sect" | "page" | "row" => r.put(s, "\n"),
        "tab" | "cell" => r.put(s, "\t"),
        "emdash" => r.put(s, "—"),
        "endash" => r.put(s, "–"),
        "lquote" => r.put(s, "‘"),
        "rquote" => r.put(s, "’"),
        "ldblquote" => r.put(s, "“"),
        "rdblquote" => r.put(s, "”"),
        "bullet" => r.put(s, "•"),
        // Word marks these with `\*`, but the text inside them belongs to the document.
        "shptxt" => s.skip = false,
        w if SKIP.contains(&w) => s.skip = true,
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_text_escapes_and_bold() {
        let src = br"{\rtf1\ansi\ansicpg1252\uc1{\fonttbl{\f0 Arial;}{\f1\fcharset204 Times;}}{\colortbl;\red0;}{\*\generator x;}
\pard\b Interviewer:\b0  caf\'e9 \u8212?yes\par
It\rquote s \{fine\}\line \u-10179?\u-8704? \f1 \'cf\'f0\f0\par}";
        let r = read(src).unwrap();
        assert_eq!(r.text, "Interviewer: café —yes\nIt’s {fine}\n😀 Пр");
        assert_eq!((r.marks[0].start, r.marks[0].end, r.marks[0].kind.as_str()), (0, 12, "bold"));
    }

    #[test]
    fn broken_input_does_not_fail() {
        for s in [&br"{\rtf1 abc"[..], br"{\rtf1 \'", br"{\rtf1 \u", br"{\rtf1\bin99999 x}", br"{\rtf1 }}}}"] {
            assert!(read(s).is_ok());
        }
        assert!(read(b"hello").is_err());
    }
}
