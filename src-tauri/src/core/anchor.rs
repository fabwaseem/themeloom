// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Text positions. Everything stored counts Unicode code points from 0, with an exclusive
//! end, in text whose line breaks are a single `\n`. That is what REFI-QDA uses, so
//! exports need no conversion.
use serde::Deserialize;

/// Code point to byte lookup. A checkpoint every 128 characters keeps it small and fast.
#[derive(Debug, Clone)]
pub struct CharIndex {
    marks: Vec<usize>,
    pub len: usize,
    bytes: usize,
}

const STEP: usize = 128;

impl CharIndex {
    pub fn new(text: &str) -> Self {
        let mut marks = Vec::with_capacity(text.len() / STEP + 1);
        let mut len = 0;
        for (b, _) in text.char_indices() {
            if len % STEP == 0 {
                marks.push(b);
            }
            len += 1;
        }
        Self { marks, len, bytes: text.len() }
    }
    pub fn byte(&self, text: &str, pos: usize) -> usize {
        if pos >= self.len {
            return self.bytes;
        }
        let from = self.marks[pos / STEP];
        text[from..].char_indices().nth(pos % STEP).map_or(self.bytes, |(b, _)| from + b)
    }
    /// The code point position of a byte offset that lies on a character boundary.
    pub fn pos(&self, text: &str, byte: usize) -> usize {
        if byte >= self.bytes {
            return self.len;
        }
        let i = self.marks.partition_point(|&m| m <= byte).saturating_sub(1);
        i * STEP + text[self.marks[i]..byte].chars().count()
    }
    pub fn slice<'a>(&self, text: &'a str, start: usize, end: usize) -> &'a str {
        let (a, b) = (self.byte(text, start.min(end)), self.byte(text, end.max(start)));
        &text[a..b]
    }
}

/// Turns any text into the stored form. The map gives, for each raw code point position
/// where the two differ, the stored position.
pub struct Normalised {
    pub text: String,
    /// Raw positions of characters that were dropped, in order.
    dropped: Vec<usize>,
}

impl Normalised {
    pub fn new(raw: &str) -> Self {
        let mut text = String::with_capacity(raw.len());
        let mut dropped = Vec::new();
        let mut it = raw.chars().enumerate().peekable();
        while let Some((i, c)) = it.next() {
            match c {
                '\u{feff}' if i == 0 => dropped.push(i),
                '\r' => {
                    if it.peek().is_some_and(|(_, n)| *n == '\n') {
                        dropped.push(i);
                    } else {
                        text.push('\n');
                    }
                }
                '\0' => dropped.push(i),
                c => text.push(c),
            }
        }
        Self { text, dropped }
    }
    /// The stored position of a raw one. A position between `\r` and `\n` lands before the break.
    pub fn map(&self, raw: usize) -> usize {
        raw - self.dropped.partition_point(|&d| d < raw)
    }
}

/// One replaced stretch of the old text, in old positions. Changes are sorted and do not overlap.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Change {
    pub from: usize,
    pub to: usize,
    pub insert: String,
}

pub fn apply(text: &str, changes: &[Change]) -> Option<String> {
    let idx = CharIndex::new(text);
    let mut out = String::with_capacity(text.len() + 64);
    let mut at = 0;
    for c in changes {
        if c.from < at || c.to < c.from || c.to > idx.len {
            return None;
        }
        out.push_str(idx.slice(text, at, c.from));
        out.push_str(&Normalised::new(&c.insert).text);
        at = c.to;
    }
    out.push_str(idx.slice(text, at, idx.len));
    Some(out)
}

/// Which side a position keeps to when text is typed exactly there.
#[derive(Clone, Copy, PartialEq)]
pub enum Stick {
    Left,
    Right,
}

/// Where a position ends up. Inside replaced text it goes to the edge named by `stick`.
pub fn map_pos(changes: &[Change], pos: usize, stick: Stick) -> usize {
    let mut shift: isize = 0;
    for c in changes {
        let ins = Normalised::new(&c.insert).text.chars().count() as isize;
        let del = (c.to - c.from) as isize;
        if c.to < pos || (c.to == pos && (c.from < pos || stick == Stick::Right)) {
            shift += ins - del;
        } else if c.from < pos {
            // Strictly inside the replaced stretch.
            return (c.from as isize + shift + if stick == Stick::Right { ins } else { 0 }) as usize;
        } else {
            break;
        }
    }
    (pos as isize + shift) as usize
}

/// A coded stretch after an edit. Typing at either edge stays outside; typing or replacing
/// inside stays inside. `None` when all of its text was deleted.
pub fn map_range(changes: &[Change], start: usize, end: usize) -> Option<(usize, usize)> {
    // A replacement that covers the whole passage keeps the passage on the new text:
    // this is what replacing a name with a pseudonym does.
    let whole = changes.iter().find(|c| c.from <= start && c.to >= end && c.from < c.to);
    if let Some(c) = whole {
        if c.insert.is_empty() {
            return None;
        }
        let a = map_pos(changes, c.from, Stick::Left);
        let n = Normalised::new(&c.insert).text.chars().count();
        // `Left` at `from` ignores an insertion there, so the new text starts at `a`.
        return Some((a, a + n));
    }
    let a = map_pos(changes, start, Stick::Right);
    let b = map_pos(changes, end, Stick::Left);
    (a < b).then_some((a, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ch(from: usize, to: usize, insert: &str) -> Change {
        Change { from, to, insert: insert.into() }
    }

    #[test]
    fn index_finds_every_position_in_mixed_text() {
        let text = "a😀é\u{301}\n日本 ".repeat(90);
        let idx = CharIndex::new(&text);
        for (i, (b, _)) in text.char_indices().enumerate() {
            assert_eq!(idx.byte(&text, i), b);
            assert_eq!(idx.pos(&text, b), i);
        }
        assert_eq!(idx.byte(&text, idx.len), text.len());
        assert_eq!(idx.byte(&text, idx.len + 99), text.len());
        assert_eq!(idx.slice(&text, 0, 4), "a😀é\u{301}");
        assert_eq!(idx.slice(&text, idx.len, idx.len + 4), "");
    }

    #[test]
    fn line_breaks_become_one_character_and_positions_follow() {
        let raw = "\u{feff}one\r\ntwo\rthree\n😀four";
        let n = Normalised::new(raw);
        assert_eq!(n.text, "one\ntwo\nthree\n😀four");
        let raw_chars: Vec<char> = raw.chars().collect();
        let new_chars: Vec<char> = n.text.chars().collect();
        for (i, c) in raw_chars.iter().enumerate() {
            if !matches!(c, '\r' | '\u{feff}') {
                assert_eq!(new_chars[n.map(i)], *c, "at {i}");
            }
        }
        assert_eq!(n.map(raw_chars.len()), new_chars.len());
    }

    #[test]
    fn edits_around_a_passage() {
        // "The quick fox" with "quick" = 4..9
        assert_eq!(map_range(&[ch(0, 0, "So. ")], 4, 9), Some((8, 13)));
        assert_eq!(map_range(&[ch(4, 4, "very ")], 4, 9), Some((9, 14)));
        assert_eq!(map_range(&[ch(9, 9, "er")], 4, 9), Some((4, 9)));
        assert_eq!(map_range(&[ch(6, 6, "xx")], 4, 9), Some((4, 11)));
        assert_eq!(map_range(&[ch(6, 11, "")], 4, 9), Some((4, 6)));
        assert_eq!(map_range(&[ch(2, 6, "")], 4, 9), Some((2, 5)));
        assert_eq!(map_range(&[ch(4, 9, "")], 4, 9), None);
        assert_eq!(map_range(&[ch(0, 13, "")], 4, 9), None);
        assert_eq!(map_range(&[ch(4, 9, "slow")], 4, 9), Some((4, 8)));
        assert_eq!(map_range(&[ch(0, 1, "A"), ch(4, 9, "slow"), ch(10, 13, "")], 4, 9), Some((4, 8)));
        assert_eq!(map_range(&[ch(20, 25, "")], 4, 9), Some((4, 9)));
    }

    /// Every character carries its own identity, so the expected passage is known without
    /// using the code under test.
    #[test]
    fn random_edits_keep_every_surviving_character() {
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let mut rnd = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n.max(1) as u64) as usize
        };
        let alphabet: Vec<char> = "abc é😀\n日\u{301}z".chars().collect();
        for _ in 0..20_000 {
            let n = 5 + rnd(60);
            let old: Vec<(usize, char)> = (0..n).map(|i| (i, alphabet[rnd(alphabet.len())])).collect();
            let text: String = old.iter().map(|x| x.1).collect();
            let start = rnd(n - 1);
            let end = start + 1 + rnd(n - start - 1);
            let mut changes = Vec::new();
            let mut at = 0;
            let mut new: Vec<(usize, char)> = Vec::new();
            while at < n && changes.len() < 4 {
                let from = at + rnd(n - at);
                let to = from + rnd((n - from).min(12) + 1);
                let insert: String = (0..rnd(4)).map(|_| alphabet[rnd(alphabet.len())]).collect();
                if from == to && insert.is_empty() {
                    break;
                }
                new.extend_from_slice(&old[at..from]);
                new.extend(insert.chars().map(|c| (usize::MAX, c)));
                changes.push(ch(from, to, &insert));
                at = to + 1;
                if at <= n {
                    new.extend_from_slice(&old[to..at]);
                } else {
                    at = n;
                }
            }
            new.extend_from_slice(&old[at.min(n)..]);
            let expect_text: String = new.iter().map(|x| x.1).collect();
            assert_eq!(apply(&text, &changes).as_deref(), Some(expect_text.as_str()));
            let survivors: Vec<usize> =
                new.iter().enumerate().filter(|(_, x)| x.0 != usize::MAX && x.0 >= start && x.0 < end).map(|x| x.0).collect();
            match map_range(&changes, start, end) {
                Some((a, b)) => {
                    assert!(a < b && b <= new.len());
                    if let (Some(first), Some(last)) = (survivors.first(), survivors.last()) {
                        assert!(a <= *first && b > *last, "lost text: {changes:?} {start}..{end}");
                    }
                    // Nothing that was outside may slip in.
                    for x in &new[a..b] {
                        assert!(x.0 == usize::MAX || (x.0 >= start && x.0 < end), "gained text: {changes:?} {start}..{end}");
                    }
                }
                None => assert!(survivors.is_empty(), "dropped: {changes:?} {start}..{end}"),
            }
        }
    }

    #[test]
    fn refuses_impossible_changes() {
        assert_eq!(apply("abc", &[ch(2, 9, "")]), None);
        assert_eq!(apply("abc", &[ch(2, 1, "")]), None);
        assert_eq!(apply("abcdef", &[ch(2, 4, ""), ch(3, 5, "")]), None);
        assert_eq!(apply("abc", &[ch(1, 2, "\r\n")]).as_deref(), Some("a\nc"));
    }
}
