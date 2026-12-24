// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Checks the quotations in a manuscript against the transcripts, word by word.
//!
//! Every stretch in quotation marks, and every paragraph that reads like a block quote, is
//! looked up in all texts. Rare shared words vote for places, the best places are compared
//! word by word, and the smallest set of changes is reported. Letter case and punctuation
//! are ignored. Words in [square brackets] are the writer's own and never count as a
//! change. An ellipsis splits a quotation into parts that must follow each other.
use super::analysis::{Ctx, Filter};
use super::model::*;
use super::search::turns;
use serde::Serialize;
use std::collections::HashMap;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Piece {
    /// same, yours (only in the manuscript), theirs (only in the transcript), added (in brackets) or gap
    pub kind: &'static str,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    /// Place in the manuscript, in code points.
    pub start: usize,
    pub end: usize,
    pub text: String,
    /// A paragraph without quotation marks.
    pub block: bool,
    /// exact, changed, missing or term
    pub verdict: &'static str,
    /// Words that differ.
    pub off: usize,
    pub pieces: Vec<Piece>,
    pub places: Vec<Selection>,
    /// The transcript before, at and after the first place, within its paragraph.
    pub said: Option<[String; 3]>,
    pub line: Option<usize>,
    pub time_ms: Option<i64>,
    pub cases: Vec<String>,
    /// Who speaks at that place, as written in the transcript.
    pub speaker: Option<String>,
    /// The case that the manuscript names beside the quotation.
    pub named: Option<String>,
    /// meaning, person, interviewer, order or spliced
    pub flags: Vec<&'static str>,
    /// How many places hold exactly these words.
    pub times: usize,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Checked {
    pub name: String,
    pub text: String,
    pub words: usize,
    pub checks: Vec<Check>,
}

#[derive(Debug, Clone)]
struct Word {
    norm: String,
    start: usize,
    end: usize,
    /// Written in square brackets.
    own: bool,
}

const NOT: [&str; 34] = [
    "not", "no", "never", "nobody", "nothing", "none", "without", "hardly", "cannot", "nicht", "kein", "keine", "nie", "niemand", "nichts", "ne", "pas", "jamais", "rien", "nunca", "nada", "nadie", "sin", "niet",
    "geen", "nooit", "non", "mai", "não", "sem", "every", "always", "all", "only",
];
const ASKING: [&str; 16] = ["interviewer", "interviewerin", "moderator", "researcher", "facilitator", "i", "q", "int", "entrevistador", "entrevistadora", "enquêteur", "intervistatore", "onderzoeker", "forscher", "forscherin", "question"];

fn negates(w: &str) -> bool {
    NOT.contains(&w) || w.ends_with("n't")
}

fn words(text: &str, from: usize) -> Vec<Word> {
    let mut out = vec![];
    let (mut byte, mut at, mut own) = (0, from, false);
    for (b, w) in text.unicode_word_indices() {
        for c in text[byte..b].chars() {
            match c {
                '[' => own = true,
                ']' => own = false,
                _ => {}
            }
            at += 1;
        }
        let n = w.chars().count();
        out.push(Word { norm: w.replace('’', "'").to_lowercase(), start: at, end: at + n, own });
        at += n;
        byte = b + w.len();
    }
    out
}

struct Text<'a> {
    id: &'a str,
    doc: &'a Doc,
    words: Vec<Word>,
    keys: Vec<u32>,
    turns: Vec<(String, usize, usize)>,
}

struct Library<'a> {
    texts: Vec<Text<'a>>,
    names: HashMap<String, u32>,
    /// Where each word occurs: text and position.
    at: Vec<Vec<(u32, u32)>>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Step {
    Same(usize, usize),
    Swap(usize, usize),
    /// A word only in the manuscript.
    Mine(usize),
    /// A word only in the transcript.
    Theirs(usize),
}

#[derive(Debug, Clone)]
struct Match {
    text: usize,
    from: usize,
    to: usize,
    cost: usize,
    steps: Vec<Step>,
}

impl<'a> Library<'a> {
    fn new(ctx: &Ctx<'a>, mut going: impl FnMut() -> bool) -> Option<Self> {
        let mut l = Library { texts: vec![], names: HashMap::new(), at: vec![] };
        for s in &ctx.w.sources {
            if !going() {
                return None;
            }
            let Some(doc) = ctx.docs.get(&s.id) else { continue };
            let list = words(&doc.text, 0);
            let mut keys = Vec::with_capacity(list.len());
            for (i, w) in list.iter().enumerate() {
                let next = l.at.len() as u32;
                let k = *l.names.entry(w.norm.clone()).or_insert(next);
                if k == next {
                    l.at.push(vec![]);
                }
                l.at[k as usize].push((l.texts.len() as u32, i as u32));
                keys.push(k);
            }
            l.texts.push(Text { id: &s.id, doc, words: list, keys, turns: turns(&doc.text) });
        }
        Some(l)
    }

    /// The closest places for these words, best first.
    fn look(&self, q: &[Word], only: Option<usize>) -> Vec<Match> {
        let keys: Vec<Option<u32>> = q.iter().map(|w| if w.own { None } else { self.names.get(&w.norm).copied() }).collect();
        let slack = q.len() / 4 + 3;
        let mut votes: HashMap<(u32, i64), f64> = HashMap::new();
        let mut order: Vec<(usize, u32)> = keys.iter().enumerate().filter_map(|(i, k)| Some((i, (*k)?))).collect();
        order.sort_by_key(|(_, k)| self.at[*k as usize].len());
        let mut looked = 0;
        for (n, (i, k)) in order.iter().enumerate() {
            let list = &self.at[*k as usize];
            // Common words add little and cost much once rarer ones have voted.
            if n >= 3 && (looked > 60_000 || list.len() > 20_000) {
                break;
            }
            looked += list.len();
            let weight = 1.0 / (1.0 + list.len() as f64).ln().max(0.7);
            for (t, p) in list {
                if only.is_some_and(|o| o != *t as usize) {
                    continue;
                }
                let d = (i64::from(*p) - *i as i64).div_euclid(slack as i64);
                *votes.entry((*t, d)).or_default() += weight;
            }
        }
        // A place can fall on the border between two buckets.
        let sum = |k: &(u32, i64)| votes.get(k).copied().unwrap_or(0.0) + votes.get(&(k.0, k.1 + 1)).copied().unwrap_or(0.0);
        let mut best: Vec<((u32, i64), f64)> = votes.keys().map(|k| (*k, sum(k))).collect();
        best.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let mut out: Vec<Match> = vec![];
        for ((t, d), _) in best.into_iter().take(24) {
            let text = &self.texts[t as usize];
            let near = d * slack as i64;
            let from = (near - slack as i64).max(0) as usize;
            let to = ((near + (q.len() + 3 * slack) as i64).max(0) as usize).min(text.keys.len());
            if from >= to {
                continue;
            }
            let m = align(q, &keys, &text.keys[from..to], t as usize, from);
            if !out.iter().any(|x| x.text == m.text && x.from == m.from) {
                out.push(m);
            }
        }
        out.sort_by_key(|m| (m.cost, m.text, m.from));
        out
    }
}

/// The cheapest way to read the quotation inside a stretch of the transcript. Both ends of
/// the stretch are free.
fn align(q: &[Word], keys: &[Option<u32>], doc: &[u32], text: usize, shift: usize) -> Match {
    let (n, m) = (q.len(), doc.len());
    let width = m + 1;
    let mut cost = vec![0u32; (n + 1) * width];
    for i in 1..=n {
        cost[i * width] = cost[(i - 1) * width] + u32::from(!q[i - 1].own);
        for j in 1..=m {
            let free = q[i - 1].own;
            let same = keys[i - 1] == Some(doc[j - 1]);
            let swap = cost[(i - 1) * width + j - 1] + u32::from(!(same || free));
            let mine = cost[(i - 1) * width + j] + u32::from(!free);
            let theirs = cost[i * width + j - 1] + 1;
            cost[i * width + j] = swap.min(mine).min(theirs);
        }
    }
    let end = (0..=m).min_by_key(|j| cost[n * width + j]).unwrap_or(0);
    let total = cost[n * width + end] as usize;
    let (mut i, mut j) = (n, end);
    let mut steps = vec![];
    while i > 0 {
        let here = cost[i * width + j];
        let free = q[i - 1].own;
        if j > 0 {
            let same = keys[i - 1] == Some(doc[j - 1]);
            if same && here == cost[(i - 1) * width + j - 1] {
                steps.push(Step::Same(i - 1, shift + j - 1));
                (i, j) = (i - 1, j - 1);
                continue;
            }
        }
        if here == cost[(i - 1) * width + j] + u32::from(!free) {
            steps.push(Step::Mine(i - 1));
            i -= 1;
        } else if j > 0 && here == cost[(i - 1) * width + j - 1] + u32::from(!free) {
            steps.push(Step::Swap(i - 1, shift + j - 1));
            (i, j) = (i - 1, j - 1);
        } else {
            steps.push(Step::Theirs(shift + j - 1));
            j -= 1;
        }
    }
    steps.reverse();
    let places = steps.iter().filter_map(|s| match s {
        Step::Same(_, d) | Step::Swap(_, d) | Step::Theirs(d) => Some(*d),
        Step::Mine(_) => None,
    });
    let (from, to) = places.fold((usize::MAX, 0), |(a, b), d| (a.min(d), b.max(d + 1)));
    Match { text, from: from.min(to), to, cost: total, steps }
}

/// A stretch of the manuscript to look up.
struct Found {
    start: usize,
    end: usize,
    block: bool,
}

/// Quotations in one paragraph, without their marks. Places count characters.
fn quotations(p: &[char], shift: usize) -> Vec<Found> {
    let mut out = vec![];
    let letter = |i: usize| p.get(i).is_some_and(|c| c.is_alphanumeric());
    let mut i = 0;
    while i < p.len() {
        let two = |c: char| p[i] == c && p.get(i + 1) == Some(&c);
        // Opening mark, its length, and what can close it.
        let (skip, close): (usize, &[char]) = match p[i] {
            '“' => (1, &['”', '‟']),
            '„' => (1, &['“', '”']),
            '«' => (1, &['»']),
            '»' => (1, &['«']),
            '"' => (1, &['"']),
            '`' if two('`') => (2, &['\'']),
            '‘' => (1, &['’']),
            '‚' => (1, &['‘', '’']),
            _ => {
                i += 1;
                continue;
            }
        };
        let start = i + skip;
        let ends = |j: usize| {
            close.contains(&p[j])
                && match p[i] {
                    // The same sign is an apostrophe inside a word.
                    '‘' | '‚' => !letter(j + 1),
                    '`' => p.get(j + 1) == Some(&'\''),
                    _ => true,
                }
        };
        match (start..p.len()).find(|j| ends(*j)) {
            Some(j) => {
                out.push(Found { start: shift + start, end: shift + j, block: false });
                i = j + 1;
            }
            // A quotation that goes on in the next paragraph has no closing mark here.
            None if p[i] == '“' || p[i] == '„' => {
                out.push(Found { start: shift + start, end: shift + p.len(), block: false });
                break;
            }
            None => i += 1,
        }
    }
    out
}

/// Parts between ellipses, as places in the quotation.
fn parts(q: &[char]) -> Vec<(usize, usize)> {
    let mut out = vec![];
    let (mut from, mut i) = (0, 0);
    while i < q.len() {
        let dots = if q[i] == '…' {
            1
        } else {
            let mut n = 0;
            let mut j = i;
            while q.get(j) == Some(&'.') || (n > 0 && q.get(j) == Some(&' ') && q.get(j + 1) == Some(&'.')) {
                n += usize::from(q[j] == '.');
                j += 1;
            }
            if n >= 3 { j - i } else { 0 }
        };
        if dots == 0 {
            i += 1;
            continue;
        }
        let wrapped = i > from && matches!(q[i - 1], '[' | '(') && matches!(q.get(i + dots), Some(']' | ')'));
        out.push((from, if wrapped { i - 1 } else { i }));
        i += dots + usize::from(wrapped);
        from = i;
    }
    out.push((from, q.len()));
    out.retain(|(a, b)| q[*a..*b].iter().any(|c| c.is_alphanumeric()));
    out
}

/// The case that the writing beside a quotation names: first in the brackets that follow
/// it, then the nearest name in the same paragraph. The list holds every other case that
/// could be meant, because a writer often names two people in one breath.
fn named(p: &[char], from: usize, to: usize, cases: &[(Vec<char>, &str)]) -> (Option<String>, Vec<String>) {
    let all: Vec<(usize, usize, &str)> = cases
        .iter()
        .flat_map(|(name, id)| {
            let n = name.len();
            (0..(p.len() + 1).saturating_sub(n))
                .filter(move |i| p[*i..*i + n] == name[..] && !(*i > 0 && p[*i - 1].is_alphanumeric()) && !p.get(*i + n).is_some_and(|c| c.is_alphanumeric()))
                .map(move |i| (i, i + n, *id))
        })
        .collect();
    let open = (to..p.len().min(to + 4)).find(|i| p[*i] == '(');
    if let Some(open) = open {
        let close = (open..p.len()).find(|i| p[*i] == ')').unwrap_or(p.len());
        if let Some(x) = all.iter().find(|x| x.0 > open && x.1 <= close) {
            return (Some(x.2.into()), vec![]);
        }
    }
    let stop = |c: &char| matches!(c, '.' | '!' | '?' | '…');
    // A name in another sentence is a weaker sign than one in the sentence of the quotation.
    let far = |x: &(usize, usize, &str)| {
        if x.1 <= from {
            (from - x.1) + if p[x.1..from].iter().any(stop) { 80 } else { 0 }
        } else {
            let ended = p[..to].iter().rfind(|c| !c.is_whitespace()).is_some_and(stop) || p[to..x.0].iter().any(stop);
            (x.0 - to) * 2 + if ended { 80 } else { 0 }
        }
    };
    let mut near: Vec<_> = all.iter().filter(|x| x.1 <= from || x.0 >= to).map(|x| (far(x), x.2)).filter(|x| x.0 <= 160).collect();
    near.sort_unstable();
    (near.first().map(|x| x.1.into()), near.iter().map(|x| x.1.into()).collect())
}

fn slice(doc: &Doc, a: usize, b: usize) -> String {
    doc.slice(a, b).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Words from `a` to `b` with the punctuation that follows, up to the next word.
fn raw(chars: &[char], list: &[Word], i: usize, base: usize) -> String {
    let end = list.get(i + 1).map_or(chars.len() + base, |w| w.start);
    chars[list[i].start - base..end - base].iter().collect()
}

pub fn check(ctx: &Ctx, name: &str, text: &str, mut tick: impl FnMut(f32) -> bool) -> Option<Checked> {
    let lib = Library::new(ctx, || tick(0.0))?;
    let cases: Vec<(Vec<char>, &str)> = ctx.w.cases.iter().filter(|c| c.name.chars().count() >= 2).map(|c| (c.name.chars().collect(), c.id.as_str())).collect();
    let mut checks = vec![];
    let total = text.chars().count().max(1);
    let mut at = 0;
    for line in text.split('\n') {
        if !tick(at as f32 / total as f32) {
            return None;
        }
        let p: Vec<char> = line.chars().collect();
        let mut list = quotations(&p, 0);
        let quoted: usize = list.iter().map(|f| f.end - f.start).sum();
        // A block quote has no marks. Its source in brackets at the end is not part of it.
        if quoted * 2 < p.len() && p.len() > 30 {
            let mut end = p.iter().rposition(|c| !c.is_whitespace()).map_or(0, |i| i + 1);
            if end > 0
                && p[end - 1] == ')'
                && let Some(o) = p[..end].iter().rposition(|c| *c == '(')
                && end - o < 60
            {
                end = o;
            }
            if let Some(c) = one(ctx, &lib, &p, &Found { start: 0, end, block: true }, &cases, at) {
                checks.push(c);
                list.clear();
            }
        }
        for f in list {
            checks.extend(one(ctx, &lib, &p, &f, &cases, at));
        }
        at += p.len() + 1;
    }
    Some(Checked { name: name.into(), text: text.into(), words: text.unicode_words().count(), checks })
}

fn one(ctx: &Ctx, lib: &Library, p: &[char], f: &Found, cases: &[(Vec<char>, &str)], at: usize) -> Option<Check> {
    let q = &p[f.start..f.end];
    let mut segments: Vec<(Vec<char>, Vec<Word>)> = parts(q)
        .into_iter()
        .map(|(a, b)| {
            let t: String = q[a..b].iter().collect();
            (q[a..b].to_vec(), words(&t, 0))
        })
        .collect();
    segments.retain(|s| !s.1.is_empty());
    let count: usize = segments.iter().map(|s| s.1.iter().filter(|w| !w.own).count()).sum();
    if count == 0 || (f.block && count < 8) {
        return None;
    }
    let (name, nearby) = named(p, f.start, f.end, cases);
    let mut c = Check {
        start: at + f.start,
        end: at + f.end,
        text: q.iter().collect::<String>().trim().into(),
        block: f.block,
        verdict: "missing",
        off: 0,
        pieces: vec![],
        places: vec![],
        said: None,
        line: None,
        time_ms: None,
        cases: vec![],
        speaker: None,
        named: name,
        flags: vec![],
        times: 0,
    };
    // The longest part finds the text, the others must follow in the same one.
    let lead = (0..segments.len()).max_by_key(|i| segments[*i].1.len())?;
    let good = |m: &Match, n: usize| if n <= 3 { m.cost == 0 } else { m.cost * 100 <= n * if f.block { 25 } else { 40 } };
    let own = |m: &Match| {
        let t = &lib.texts[m.text];
        let s = Selection { source_id: t.id.into(), start: Some(t.words[m.from].start as i64), end: Some(t.words[m.to - 1].end as i64), ..Default::default() };
        ctx.cases_of(&s).into_iter().map(str::to_string).collect::<Vec<_>>()
    };
    let first: Vec<Match> = lib.look(&segments[lead].1, None).into_iter().filter(|m| m.to > m.from).collect();
    let n = segments[lead].1.len();
    let Some(top) = first.first().filter(|m| good(m, n)).map(|m| m.cost) else {
        if f.block {
            return None;
        }
        // Two or three words that nobody said are a term or a title, not a quotation.
        if count <= 3 {
            c.verdict = "term";
        }
        return Some(c);
    };
    let same: Vec<&Match> = first.iter().filter(|m| m.cost == top).collect();
    c.times = same.len();
    // The same words can occur twice: take the ones of the person the writer names.
    let chosen = same.iter().find(|m| c.named.as_ref().is_some_and(|x| own(m).contains(x))).or(same.first()).copied()?.clone();
    if count <= 2 {
        c.verdict = "term";
    }
    let home = chosen.text;
    let mut found: Vec<Option<Match>> = vec![];
    for (i, s) in segments.iter().enumerate() {
        if i == lead {
            found.push(Some(chosen.clone()));
            continue;
        }
        let n = s.1.len();
        let inside: Vec<Match> = lib.look(&s.1, Some(home)).into_iter().filter(|m| m.to > m.from && good(m, n)).collect();
        let best = inside.first().map(|m| m.cost);
        // Among equal places prefer the nearest one on the right side of the lead.
        let pick = inside
            .into_iter()
            .filter(|m| Some(m.cost) == best)
            .min_by_key(|m| {
                let right = if i > lead { m.from >= chosen.to } else { m.to <= chosen.from };
                (!right, m.from.abs_diff(chosen.from))
            });
        found.push(pick.or_else(|| {
            let m = lib.look(&s.1, None).into_iter().find(|m| m.to > m.from && good(m, n))?;
            c.flags.push("spliced");
            Some(m)
        }));
    }
    if found.windows(2).any(|w| matches!(w, [Some(a), Some(b)] if a.text == b.text && b.from < a.to)) {
        c.flags.push("order");
    }
    for (i, (m, (chars, list))) in found.iter().zip(&segments).enumerate() {
        if i > 0 {
            c.pieces.push(Piece { kind: "gap", text: "…".into() });
        }
        let Some(m) = m else {
            c.off += list.len();
            c.pieces.push(Piece { kind: "yours", text: chars.iter().collect::<String>().trim().into() });
            continue;
        };
        let t = &lib.texts[m.text];
        c.off += m.cost;
        for s in &m.steps {
            let mut put = |kind: &'static str, text: String| match c.pieces.last_mut() {
                Some(l) if l.kind == kind => {
                    if !l.text.ends_with(char::is_whitespace) {
                        l.text.push(' ');
                    }
                    l.text.push_str(&text);
                }
                _ => c.pieces.push(Piece { kind, text }),
            };
            match *s {
                Step::Same(i, _) => put("same", raw(chars, list, i, 0)),
                Step::Mine(i) => put(if list[i].own { "added" } else { "yours" }, raw(chars, list, i, 0)),
                Step::Theirs(d) => put("theirs", t.words[d].text(t.doc)),
                Step::Swap(i, d) => {
                    put("theirs", t.words[d].text(t.doc));
                    put(if list[i].own { "added" } else { "yours" }, raw(chars, list, i, 0));
                }
            }
            let turned = match *s {
                Step::Mine(i) if !list[i].own => negates(&list[i].norm),
                Step::Theirs(d) => negates(&t.words[d].norm),
                Step::Swap(i, d) => negates(&t.words[d].norm) || (!list[i].own && negates(&list[i].norm)),
                _ => false,
            };
            if turned && !c.flags.contains(&"meaning") {
                c.flags.push("meaning");
            }
        }
        c.places.push(Selection { source_id: t.id.into(), start: Some(t.words[m.from].start as i64), end: Some(t.words[m.to - 1].end as i64), ..Default::default() });
    }
    if c.verdict != "term" {
        c.verdict = if c.off == 0 { "exact" } else { "changed" };
    }
    c.said = c.places.first().and_then(|p| {
        let (a, b) = p.text()?;
        let doc = ctx.docs.get(&p.source_id)?;
        let (from, to) = (a.saturating_sub(160), (b + 160).min(doc.idx.len));
        // Cut at the paragraph, else at a word.
        let before = doc.slice(from, a);
        let before = before.rsplit('\n').next().filter(|x| x.len() < before.len() || from == 0).unwrap_or_else(|| before.split_once(' ').map_or(before, |x| x.1));
        let after = doc.slice(b, to);
        let after = after.split('\n').next().filter(|x| x.len() < after.len() || to == doc.idx.len).unwrap_or_else(|| after.rsplit_once(' ').map_or(after, |x| x.0));
        Some([before.into(), doc.slice(a, b).into(), after.into()])
    });
    let t = &lib.texts[home];
    let (a, b) = (t.words[chosen.from].start, t.words[chosen.to - 1].end);
    let q = ctx.quote(&Selection { source_id: t.id.into(), start: Some(a as i64), end: Some(b as i64), ..Default::default() }, &Filter::default());
    (c.line, c.time_ms, c.cases) = (q.line, q.time_ms, q.cases);
    c.speaker = t.turns.iter().rfind(|x| x.1 <= a && a < x.2).map(|x| x.0.clone());
    if c.verdict != "term" {
        if c.speaker.as_ref().is_some_and(|s| ASKING.contains(&s.trim().trim_end_matches(|x: char| x.is_ascii_digit() || x == ' ').to_lowercase().as_str())) {
            c.flags.push("interviewer");
        }
        if c.named.as_ref().is_some_and(|n| !c.cases.is_empty() && !c.cases.contains(n)) && !nearby.iter().any(|n| c.cases.contains(n)) {
            c.flags.push("person");
        }
    }
    Some(c)
}

impl Word {
    fn text(&self, doc: &Doc) -> String {
        slice(doc, self.start, self.end)
    }
}

/// The words exactly as they stand in the transcript, to copy into the manuscript.
pub fn right_words(ctx: &Ctx, places: &[Selection]) -> String {
    places.iter().filter_map(|s| Some(slice(ctx.docs.get(&s.source_id)?, s.start? as usize, s.end? as usize))).collect::<Vec<_>>().join(" […] ")
}

/// Turns the quotation commands of LaTeX into plain marks and drops the rest of its syntax.
pub fn from_latex(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let body = s.split_once("\\begin{document}").map_or(s, |x| x.1);
    for line in body.lines() {
        let mut line = line.trim();
        // A comment runs from an unescaped percent sign to the end of the line.
        if let Some(i) = line.match_indices('%').find(|(i, _)| *i == 0 || !line[..*i].ends_with('\\')).map(|x| x.0) {
            line = line[..i].trim_end();
            if line.is_empty() {
                continue;
            }
        }
        if line.is_empty() || line.starts_with("\\begin") || line.starts_with("\\end") || line.starts_with("\\item") || line.starts_with("\\section") || line.starts_with("\\subsection") || line.starts_with("\\chapter") {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            if line.starts_with("\\begin") || line.starts_with("\\end") || line.is_empty() {
                continue;
            }
        } else if !out.is_empty() && !out.ends_with('\n') {
            out.push(' ');
        }
        let mut it = line.chars().peekable();
        // What closes each open brace.
        let mut open: Vec<&str> = vec![];
        while let Some(c) = it.next() {
            match c {
                '\\' => {
                    let mut name = String::new();
                    while it.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
                        name.extend(it.next());
                    }
                    match name.as_str() {
                        "" => match it.next() {
                            Some('\\') => out.push('\n'),
                            Some(c) => out.push(c),
                            None => {}
                        },
                        "dots" | "ldots" | "textellipsis" => out.push('…'),
                        "enquote" | "textquote" => {
                            if it.peek() == Some(&'{') {
                                it.next();
                                out.push('“');
                                open.push("”");
                            }
                        }
                        "cite" | "citep" | "citet" | "parencite" | "textcite" | "autocite" | "footcite" | "ref" | "label" | "cref" | "autoref" => {
                            while it.peek() == Some(&'[') {
                                it.by_ref().find(|c| *c == ']');
                            }
                            if it.peek() == Some(&'{') {
                                it.by_ref().find(|c| *c == '}');
                            }
                        }
                        _ => {}
                    }
                }
                '{' => open.push(""),
                '}' => out.push_str(open.pop().unwrap_or("")),
                '~' => out.push(' '),
                c => out.push(c),
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    const MARTA: &str = "Interviewer: Do you not get tired of toasters?\nMarta: I have a hook with my name on it. That sounds like nothing, but nobody gives you a hook if they expect you to leave.\nInterviewer: And the zips?\nMarta: The zips are an excuse. I would not say that at the general meeting, but the zips are an excuse.";
    const JORIS: &str = "Interviewer: What is hard?\nJoris: I don’t like December. We were three people for forty visitors 😀 and I went home without my coat.\nJoris: The radio still had a voice.";

    fn whole() -> (Whole, HashMap<String, Arc<Doc>>) {
        let mut w = Whole::default();
        let mut docs = HashMap::new();
        for (id, name, text) in [("m", "Marta", MARTA), ("j", "Joris", JORIS)] {
            w.sources.push(Source { id: id.into(), kind: "text".into(), name: format!("Interview {name}"), ..Default::default() });
            w.cases.push(Case { id: format!("c{id}"), name: name.into(), ..Default::default() });
            w.case_links.push(CaseLink { id: format!("l{id}"), case_id: format!("c{id}"), source_id: id.into(), selection_id: None });
            docs.insert(id.to_string(), Doc::new(text.into()));
        }
        (w, docs)
    }
    fn run(text: &str) -> Vec<Check> {
        let (w, docs) = whole();
        check(&Ctx::new(&w, &docs), "d", text, |_| true).unwrap().checks
    }
    fn first(text: &str) -> Check {
        run(text).into_iter().next().unwrap()
    }
    fn at(c: &Check) -> String {
        let (_, docs) = whole();
        let p = &c.places[0];
        docs[&p.source_id].slice(p.start.unwrap() as usize, p.end.unwrap() as usize).into()
    }

    #[test]
    fn true_quotations_pass_whatever_the_marks() {
        for (a, b) in [("“", "”"), ("\"", "\""), ("„", "“"), ("«", "»"), ("‘", "’"), ("``", "''")] {
            let c = first(&format!("As Marta says, {a}nobody gives you a hook if they expect you to leave{b} and stays."));
            assert_eq!((c.verdict, c.off, c.flags.len()), ("exact", 0, 0), "{a}");
            assert_eq!(at(&c), "nobody gives you a hook if they expect you to leave");
            assert_eq!((c.line, c.cases, c.speaker.as_deref()), (Some(2), vec!["cm".to_string()], Some("Marta")));
        }
    }

    #[test]
    fn positions_are_exact_in_both_texts() {
        let text = "Ça va 😀. Joris: “We were three people for forty visitors 😀 and I went home”.";
        let c = first(text);
        let quoted: String = text.chars().skip(c.start).take(c.end - c.start).collect();
        assert_eq!(quoted, "We were three people for forty visitors 😀 and I went home");
        assert_eq!(at(&c), quoted);
    }

    #[test]
    fn capitals_and_punctuation_do_not_count_as_changes() {
        assert_eq!(first("“Nobody gives you a hook, if they expect you to leave!”").verdict, "exact");
        // Straight and curly apostrophes are the same word.
        assert_eq!(first("“I don't like December”").verdict, "exact");
    }

    #[test]
    fn every_change_is_shown() {
        let c = first("“nobody gives you a peg if they really expect you to leave”");
        assert_eq!((c.verdict, c.off), ("changed", 2));
        let show: Vec<(&str, &str)> = c.pieces.iter().map(|p| (p.kind, p.text.trim())).collect();
        assert_eq!(show, [("same", "nobody gives you a"), ("theirs", "hook"), ("yours", "peg"), ("same", "if they"), ("yours", "really"), ("same", "expect you to leave")]);
        assert!(!c.flags.contains(&"meaning"));
    }

    #[test]
    fn a_lost_not_is_flagged() {
        let c = first("“I would say that at the general meeting, but the zips are an excuse.”");
        assert_eq!((c.verdict, c.off, c.flags), ("changed", 1, vec!["meaning"]));
        let c = first("“I like December”");
        assert_eq!(c.verdict, "term");
    }

    #[test]
    fn brackets_and_ellipses_are_the_writers_right() {
        let c = first("“nobody gives [a person] a hook if they expect [them] to leave”");
        assert_eq!((c.verdict, c.off), ("exact", 0), "{:?}", c.pieces);
        for dots in ["…", "...", ". . .", "[…]", "[...]", "(…)"] {
            let c = first(&format!("“I have a hook with my name on it {dots} nobody gives you a hook”"));
            assert_eq!((c.verdict, c.places.len(), c.flags.len()), ("exact", 2, 0), "{dots}");
        }
    }

    #[test]
    fn parts_must_come_from_one_text_in_order() {
        assert_eq!(first("“The zips are an excuse … I have a hook with my name on it”").flags, ["order"]);
        let c = first("“I have a hook with my name on it … The radio still had a voice”");
        assert_eq!(c.flags, ["spliced"]);
    }

    #[test]
    fn invented_quotations_are_not_found() {
        let c = first("Marta said: “The community gives my whole week a rhythm and a purpose.”");
        assert_eq!((c.verdict, c.places.len()), ("missing", 0));
        assert_eq!(first("a so-called “repair café” opened").verdict, "term");
    }

    #[test]
    fn the_right_person_is_checked() {
        assert_eq!(first("“The radio still had a voice” (Marta, 71)").flags, ["person"]);
        assert!(first("“The radio still had a voice” (Joris, 68). Marta agreed.").flags.is_empty());
        assert_eq!(first("Marta explained that “The radio still had a voice”.").flags, ["person"]);
        // The next sentence is about somebody else.
        assert_eq!(first("Joris is sad: “The radio still had a voice.” Marta says no.").named.as_deref(), Some("cj"));
        assert!(first("Marta and Joris both laugh: “That sounds like nothing, but nobody gives you a hook”").flags.is_empty());
        assert_eq!(first("“Do you not get tired of toasters” (Marta)").flags, ["interviewer"]);
    }

    #[test]
    fn block_quotes_need_no_marks() {
        let c = run("Before.\nWe were three people for forty visitors and I went home without my coat. (Joris, 68)\nThe café has three people for all its visitors, which is hard in December and in every other month.");
        assert_eq!(c.len(), 1);
        assert_eq!((c[0].block, c[0].verdict, c[0].named.as_deref()), (true, "exact", Some("cj")));
    }

    #[test]
    fn latex_is_read_as_text() {
        let t = from_latex("\\documentclass{x}\n\\begin{document}\nMarta \\emph{says} \\enquote{The zips are an excuse} \\citep[3]{a}. % no\n``I have a \\textbf{hook} with my\nname on it''\n\\begin{quote}\nA block.\n\\end{quote}");
        assert_eq!(t.trim(), "Marta says “The zips are an excuse” . ``I have a hook with my name on it''\nA block.");
    }

    #[test]
    fn a_long_study_is_checked_quickly() {
        let mut w = Whole::default();
        let mut docs = HashMap::new();
        // 60 interviews of 10,000 words from a small vocabulary, the hard case for lookups.
        let mut r = 7u64;
        let mut next = |n: u64| {
            r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (r >> 33) % n
        };
        let mut said = vec![];
        for i in 0..60 {
            let text: Vec<String> = (0..10_000).map(|_| format!("w{}", (next(60) * next(60)) % 3000)).collect();
            said.push(text[4000..4030].join(" "));
            w.sources.push(Source { id: i.to_string(), ..Default::default() });
            docs.insert(i.to_string(), Doc::new(text.join(" ")));
        }
        let draft: String = said.iter().map(|s| format!("They said “{s}”.\n")).collect();
        let t = std::time::Instant::now();
        let c = check(&Ctx::new(&w, &docs), "d", &draft, |_| true).unwrap().checks;
        println!("60 quotations against 600,000 words: {:?}", t.elapsed());
        assert_eq!(c.len(), 60);
        for (i, c) in c.iter().enumerate() {
            assert_eq!((c.verdict, c.places[0].source_id.as_str()), ("exact", i.to_string().as_str()));
        }
    }
}
