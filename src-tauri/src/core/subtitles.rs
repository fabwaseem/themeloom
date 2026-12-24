// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! SRT and WebVTT, plus times written inside plain transcripts.
use super::model::{Mark, Sync, new_id};
use super::readers::Rich;
use crate::error::{AppError, Result};

/// `hh:mm:ss,mmm`, `mm:ss.mmm` or `hh:mm:ss`.
pub fn time(s: &str) -> Option<i64> {
    let s = s.trim();
    let (clock, frac) = s.split_once([',', '.']).unwrap_or((s, ""));
    let parts: Vec<i64> = clock.split(':').map(|p| p.parse().ok().filter(|n| (0..1_000_000).contains(n))).collect::<Option<_>>()?;
    let secs = match parts[..] {
        [m, s] if s < 60 => m * 60 + s,
        [h, m, s] if m < 60 && s < 60 => h * 3600 + m * 60 + s,
        _ => return None,
    };
    if !frac.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let ms: i64 = format!("{frac:0<3}").get(..3)?.parse().ok()?;
    Some(secs * 1000 + ms)
}

struct Cue {
    from: i64,
    to: i64,
    text: String,
}

/// Tags such as `<i>` go; `<v Ana>` becomes a speaker name.
fn clean(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(a) = rest.find('<') {
        out.push_str(&rest[..a]);
        let Some(b) = rest[a..].find('>') else {
            out.push_str(&rest[a..]);
            rest = "";
            break;
        };
        let tag = &rest[a + 1..a + b];
        if let Some(who) = tag.strip_prefix("v ").or_else(|| tag.strip_prefix("v.").and_then(|t| t.split_once(' ')).map(|t| t.1)) {
            out.push_str(who.trim());
            out.push_str(": ");
        } else if !tag.starts_with(|c: char| c.is_alphabetic() || c == '/' || c.is_ascii_digit()) {
            out.push_str(&rest[a..=a + b]);
        }
        rest = &rest[a + b + 1..];
    }
    out.push_str(rest);
    out.replace("&lt;", "<").replace("&gt;", ">").replace("&nbsp;", "\u{a0}").replace("&amp;", "&").trim().to_string()
}

pub fn read(text: &str) -> Result<Rich> {
    let mut cues: Vec<Cue> = vec![];
    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        if let Some((a, b)) = lines[i].split_once("-->")
            && let (Some(from), Some(to)) = (time(a), b.split_whitespace().next().and_then(time))
        {
            i += 1;
            let mut words: Vec<String> = vec![];
            while i < lines.len() && !lines[i].trim().is_empty() && !lines[i].contains("-->") {
                words.push(clean(lines[i]));
                i += 1;
            }
            words.retain(|w| !w.is_empty());
            // A missing blank line leaves the next cue's number at the end of this one.
            if i < lines.len() && lines[i].contains("-->") && words.last().is_some_and(|w| w.chars().all(|c| c.is_ascii_digit())) {
                words.pop();
            }
            if !words.is_empty() {
                cues.push(Cue { from, to: to.max(from), text: words.join(" ") });
            }
        } else {
            i += 1;
        }
    }
    if cues.is_empty() {
        return Err(AppError::format("No subtitles with times were found in this file.").hint("Check that it is an SRT or VTT file. Plain text can be imported as TXT."));
    }
    cues.sort_by_key(|c| c.from);
    let mut out = Rich::default();
    let mut len = 0i64;
    for (i, c) in cues.iter().enumerate() {
        if i > 0 {
            out.text.push('\n');
            len += 1;
        }
        let n = c.text.chars().count() as i64;
        out.sync.push(Sync { id: new_id(), pos: len, ms: c.from });
        out.text.push_str(&c.text);
        len += n;
        // The end matters when silence follows; otherwise the next start says the same.
        if cues.get(i + 1).is_none_or(|x| x.from > c.to) {
            out.sync.push(Sync { id: new_id(), pos: len, ms: c.to });
        }
        if let Some(e) = speaker(&c.text) {
            out.marks.push(Mark { start: len - n, end: len - n + e as i64, kind: "bold".into() });
        }
    }
    Ok(out)
}

/// Length of a `Name:` label at the start of a line, colon included.
pub fn speaker(line: &str) -> Option<usize> {
    let head: String = line.chars().take(42).collect();
    let n = head.chars().position(|c| c == ':')?;
    let name: String = head.chars().take(n).collect();
    let ok = n > 0
        && name.starts_with(|c: char| c.is_uppercase() || (c.is_alphabetic() && !c.is_lowercase()))
        && name.split_whitespace().count() <= 4
        && !name.contains(['.', '?', '!', ',', ';', '"', '“', '/'])
        && !name.ends_with(' ');
    let after = line.chars().nth(n + 1);
    (ok && after.is_none_or(char::is_whitespace)).then_some(n + 1)
}

/// Times such as `[00:01:12]` or `(1:12)` in a transcript, which become sync points. The
/// text keeps them, because people quote them.
pub fn times_in(text: &str) -> Vec<Sync> {
    let mut out: Vec<Sync> = vec![];
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let close = match chars[i] {
            '[' => ']',
            '(' => ')',
            '#' => '#',
            _ => {
                i += 1;
                continue;
            }
        };
        if let Some(n) = chars[i + 1..].iter().take(14).position(|c| *c == close) {
            let inner: String = chars[i + 1..i + 1 + n].iter().collect();
            if let Some(ms) = time(inner.replace('-', ".").trim())
                && out.last().is_none_or(|l| l.ms <= ms)
            {
                out.push(Sync { id: new_id(), pos: i as i64, ms });
                i += n + 1;
            }
        }
        i += 1;
    }
    if out.len() < 2 { vec![] } else { out }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srt_keeps_times_at_exact_positions() {
        let r = read("1\r\n00:00:01,000 --> 00:00:02,500\r\nAna: <i>Hello</i>\r\nthere\r\n\r\n2\n00:00:02,500 --> 00:00:04,000\nDee 😀\n\n3\n00:01:00,000 --> 00:01:01,000\nEnd").unwrap();
        assert_eq!(r.text, "Ana: Hello there\nDee 😀\nEnd");
        let got: Vec<_> = r.sync.iter().map(|s| (s.pos, s.ms)).collect();
        assert_eq!(got, [(0, 1000), (17, 2500), (22, 4000), (23, 60000), (26, 61000)]);
        assert_eq!((r.marks[0].start, r.marks[0].end), (0, 4));
    }

    #[test]
    fn vtt_voices_settings_and_notes() {
        let r = read("WEBVTT\n\nNOTE hidden\n\nintro\n00:01.000 --> 00:02.000 align:start\n<v Ben>5 < 6 &amp; more\n").unwrap();
        assert_eq!(r.text, "Ben: 5 < 6 & more");
        assert!(read("WEBVTT\n\nnothing").is_err());
    }

    #[test]
    fn times_and_speakers() {
        assert_eq!(time("1:02:03.5"), Some(3_723_500));
        assert_eq!(time("61:05"), Some(3_665_000));
        assert_eq!(time("1:75"), None);
        assert_eq!(time("abc"), None);
        assert_eq!(speaker("Interviewer: so"), Some(12));
        assert_eq!(speaker("P1: yes"), Some(3));
        assert_eq!(speaker("I thought about it, then: no"), None);
        assert_eq!(speaker("See http://x"), None);
        let t = times_in("[00:00] Hi\nYes (see page) [00:01:12] go [00:00:05]");
        assert_eq!(t.iter().map(|s| (s.pos, s.ms)).collect::<Vec<_>>(), [(0, 0), (26, 72000)]);
    }
}
