// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Questions about a coded project. Counts shown in tables and the quotes behind them come
//! from the same functions, so they always match.
use super::model::*;
use super::refi::time_at;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AttributeTest {
    pub attribute: String,
    /// is, isNot, atLeast, atMost, contains, empty
    pub op: String,
    pub value: String,
}

/// Empty lists mean no limit.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Filter {
    pub sources: Vec<String>,
    pub groups: Vec<String>,
    pub cases: Vec<String>,
    pub users: Vec<String>,
    pub attributes: Vec<AttributeTest>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Query {
    /// Quotes with at least one of these codes. Empty means any code.
    pub any: Vec<String>,
    pub all: Vec<String>,
    pub none: Vec<String>,
    pub near: Vec<String>,
    /// line, words or source
    pub near_by: String,
    pub near_words: usize,
    pub subcodes: bool,
    /// Return only the parts where the codes meet, instead of whole quotes.
    pub shared: bool,
    pub text: String,
    pub examples: bool,
    pub filter: Filter,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QuoteCode {
    pub coding_id: String,
    pub code_id: String,
    pub user_id: Option<String>,
    pub example: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Quote {
    /// Empty when the quote is a shared part and not a stored passage.
    pub selection_id: String,
    pub place: Selection,
    pub text: String,
    /// Line number in the source, from 1.
    pub line: Option<usize>,
    pub time_ms: Option<i64>,
    pub codes: Vec<QuoteCode>,
    pub cases: Vec<String>,
    pub memos: usize,
}

pub struct Ctx<'a> {
    pub w: &'a Whole,
    pub docs: &'a HashMap<String, Arc<Doc>>,
    by_source: HashMap<&'a str, Vec<&'a Selection>>,
    codings: HashMap<&'a str, Vec<&'a Coding>>,
    parents: HashMap<&'a str, Option<&'a str>>,
    selections: HashMap<&'a str, &'a Selection>,
    links: HashMap<&'a str, Vec<&'a CaseLink>>,
    values: HashMap<(&'a str, &'a str), &'a str>,
}

impl<'a> Ctx<'a> {
    pub fn new(w: &'a Whole, docs: &'a HashMap<String, Arc<Doc>>) -> Self {
        let mut by_source: HashMap<&str, Vec<&Selection>> = HashMap::new();
        for s in &w.selections {
            by_source.entry(&s.source_id).or_default().push(s);
        }
        let mut codings: HashMap<&str, Vec<&Coding>> = HashMap::new();
        for c in &w.codings {
            codings.entry(&c.selection_id).or_default().push(c);
        }
        let mut links: HashMap<&str, Vec<&CaseLink>> = HashMap::new();
        for l in &w.case_links {
            links.entry(&l.source_id).or_default().push(l);
        }
        Self {
            by_source,
            codings,
            links,
            parents: w.codes.iter().map(|c| (c.id.as_str(), c.parent_id.as_deref())).collect(),
            selections: w.selections.iter().map(|s| (s.id.as_str(), s)).collect(),
            values: w.values.iter().map(|v| ((v.attribute_id.as_str(), v.target_id.as_str()), v.value.as_str())).collect(),
            w,
            docs,
        }
    }

    /// The codes themselves and, when asked, everything below them.
    pub fn expand(&self, codes: &[String], subcodes: bool) -> HashSet<&'a str> {
        let want: HashSet<&str> = codes.iter().map(String::as_str).collect();
        self.w
            .codes
            .iter()
            .filter(|c| {
                let mut at = Some(c.id.as_str());
                let mut steps = 0;
                while let Some(id) = at {
                    if want.contains(id) {
                        return true;
                    }
                    steps += 1;
                    if !subcodes || steps > 64 {
                        return false;
                    }
                    at = self.parents.get(id).copied().flatten();
                }
                false
            })
            .map(|c| c.id.as_str())
            .collect()
    }

    fn sync(&self, source: &str) -> &'a [Sync] {
        self.w.bodies.get(source).map_or(&[], |b| b.sync.as_slice())
    }
    fn time(&self, s: &Selection) -> Option<(i64, i64)> {
        s.time().or_else(|| {
            let sync = self.sync(&s.source_id);
            let (a, b) = s.text()?;
            Some((time_at(sync, a as i64)?, time_at(sync, b as i64)?))
        })
    }

    /// Whether two passages of the same source share anything.
    pub fn meet(&self, a: &Selection, b: &Selection) -> bool {
        if a.source_id != b.source_id {
            return false;
        }
        if a.id == b.id || a.is_whole() || b.is_whole() {
            return true;
        }
        if let (Some(x), Some(y)) = (a.text(), b.text()) {
            return x.0 < y.1 && y.0 < x.1;
        }
        if let (Some(x), Some(y)) = (a.region(), b.region()) {
            return x.0 == y.0 && x.1 < y.3 && y.1 < x.3 && x.2 < y.4 && y.2 < x.4;
        }
        matches!((self.time(a), self.time(b)), (Some(x), Some(y)) if x.0 < y.1 && y.0 < x.1)
    }

    fn close(&self, a: &Selection, b: &Selection, q: &Query) -> bool {
        if q.near_by == "source" {
            return a.source_id == b.source_id;
        }
        if self.meet(a, b) {
            return true;
        }
        if let (Some(x), Some(y), Some(d)) = (a.text(), b.text(), self.docs.get(&a.source_id)) {
            let gap = if x.1 <= y.0 { d.slice(x.1, y.0) } else { d.slice(y.1, x.0) };
            return if q.near_by == "line" { !gap.contains('\n') } else { gap.unicode_words().take(q.near_words + 1).count() <= q.near_words };
        }
        if let (Some(x), Some(y)) = (self.time(a), self.time(b)) {
            // Speech runs at about 150 words a minute, 400 ms each. A line counts as 20 words.
            let words = if q.near_by == "line" { 20 } else { q.near_words as i64 };
            return (y.0 - x.1).max(x.0 - y.1) <= words * 400;
        }
        false
    }

    pub fn cases_of(&self, s: &Selection) -> Vec<&'a str> {
        let mut out: Vec<&str> = vec![];
        for l in self.links.get(s.source_id.as_str()).into_iter().flatten() {
            let covers = match &l.selection_id {
                None => true,
                Some(id) => self.selections.get(id.as_str()).is_some_and(|x| self.meet(x, s)),
            };
            if covers && !out.contains(&l.case_id.as_str()) {
                out.push(&l.case_id);
            }
        }
        out
    }

    fn passes(&self, t: &AttributeTest, target: Option<&str>, source: &str) -> bool {
        let value = target.and_then(|c| self.values.get(&(t.attribute.as_str(), c))).or_else(|| self.values.get(&(t.attribute.as_str(), source))).copied();
        test_value(value, t)
    }

    pub fn source_ok(&self, id: &str, f: &Filter) -> bool {
        (f.sources.is_empty() || f.sources.iter().any(|s| s == id))
            && (f.groups.is_empty() || self.w.sets.iter().any(|g| f.groups.contains(&g.id) && g.members.iter().any(|m| m.id == id)))
    }

    fn ok(&self, s: &Selection, f: &Filter) -> bool {
        if !self.source_ok(&s.source_id, f) {
            return false;
        }
        if f.cases.is_empty() && f.attributes.is_empty() {
            return true;
        }
        let cases = self.cases_of(s);
        if !f.cases.is_empty() && !cases.iter().any(|c| f.cases.iter().any(|x| x == c)) {
            return false;
        }
        let all = |c: Option<&str>| f.attributes.iter().all(|t| self.passes(t, c, &s.source_id));
        f.attributes.is_empty()
            || cases.iter().filter(|c| f.cases.is_empty() || f.cases.iter().any(|x| x == *c)).any(|c| all(Some(c)))
            || (cases.is_empty() && all(None))
    }

    fn coded_by(&self, s: &Selection, codes: &HashSet<&str>, f: &Filter) -> bool {
        self.codings.get(s.id.as_str()).into_iter().flatten().any(|c| (codes.is_empty() || codes.contains(c.code_id.as_str())) && user_ok(c, f))
    }

    pub fn retrieve(&self, q: &Query) -> Vec<Quote> {
        let any = self.expand(&q.any, q.subcodes);
        // A deleted code must not turn into "any code".
        if !q.any.is_empty() && any.is_empty() {
            return vec![];
        }
        let all: Vec<HashSet<&str>> = q.all.iter().map(|c| self.expand(std::slice::from_ref(c), q.subcodes)).collect();
        let near: Vec<HashSet<&str>> = q.near.iter().map(|c| self.expand(std::slice::from_ref(c), q.subcodes)).collect();
        let none = self.expand(&q.none, q.subcodes);
        let words = q.text.to_lowercase();
        let mut out = vec![];
        for src in &self.w.sources {
            if !self.source_ok(&src.id, &q.filter) {
                continue;
            }
            let Some(list) = self.by_source.get(src.id.as_str()) else { continue };
            let with = |codes: &HashSet<&str>| list.iter().copied().filter(|s| self.coded_by(s, codes, &q.filter)).collect::<Vec<_>>();
            let base = with(&any);
            if base.is_empty() {
                continue;
            }
            let must: Vec<Vec<&Selection>> = all.iter().map(&with).collect();
            let close: Vec<Vec<&Selection>> = near.iter().map(&with).collect();
            let not = if q.none.is_empty() { vec![] } else { with(&none) };
            let found: Vec<Selection> = if q.shared && !all.is_empty() {
                let mut now = self.stretches(&base);
                for m in &must {
                    now = self.shared(&now, &self.stretches(m));
                }
                now
            } else {
                base.iter().filter(|s| must.iter().all(|m| m.iter().any(|x| self.meet(s, x)))).map(|s| (*s).clone()).collect()
            };
            for s in found {
                if !self.ok(&s, &q.filter)
                    || not.iter().any(|x| self.meet(&s, x))
                    || !close.iter().all(|c| c.iter().any(|x| self.close(&s, x, q)))
                {
                    continue;
                }
                let quote = self.quote(&s, &q.filter);
                if (words.is_empty() || quote.text.to_lowercase().contains(&words)) && (!q.examples || quote.codes.iter().any(|c| c.example && (any.is_empty() || any.contains(c.code_id.as_str())))) {
                    out.push(quote);
                }
            }
        }
        out
    }

    pub fn quote(&self, s: &Selection, f: &Filter) -> Quote {
        let doc = self.docs.get(&s.source_id);
        let text = s.text().and_then(|(a, b)| doc.map(|d| d.slice(a, b).to_string())).unwrap_or_default();
        let line = s.text().and_then(|(a, _)| doc.map(|d| d.slice(0, a).matches('\n').count() + 1));
        let stored = self.selections.contains_key(s.id.as_str());
        let codes = if stored {
            self.codings.get(s.id.as_str()).into_iter().flatten().filter(|c| user_ok(c, f)).map(|c| quote_code(c)).collect()
        } else {
            let mut seen = HashSet::new();
            self.by_source
                .get(s.source_id.as_str())
                .into_iter()
                .flatten()
                .filter(|x| self.meet(x, s))
                .flat_map(|x| self.codings.get(x.id.as_str()).into_iter().flatten())
                .filter(|c| user_ok(c, f) && seen.insert(c.code_id.as_str()))
                .map(|c| quote_code(c))
                .collect()
        };
        let mut place = s.clone();
        if !stored {
            place.id = String::new();
        }
        Quote {
            selection_id: place.id.clone(),
            text,
            line,
            time_ms: self.time(s).map(|t| t.0),
            codes,
            cases: self.cases_of(s).into_iter().map(str::to_string).collect(),
            memos: self.w.memos.iter().filter(|m| m.links.iter().any(|l| l.id == s.id)).count(),
            place,
        }
    }

    /// Overlapping passages joined, so that text coded twice counts once.
    fn stretches(&self, list: &[&Selection]) -> Vec<Selection> {
        let mut out: Vec<Selection> = vec![];
        let mut text: Vec<&Selection> = list.iter().copied().filter(|s| s.text().is_some()).collect();
        text.sort_by_key(|s| s.text());
        for s in text {
            match out.last_mut() {
                Some(l) if l.end >= s.start => l.end = l.end.max(s.end),
                _ => out.push(Selection { page: None, x1: None, y1: None, x2: None, y2: None, t1: None, t2: None, ..s.clone() }),
            }
        }
        out.extend(list.iter().filter(|s| s.text().is_none()).map(|s| (*s).clone()));
        out
    }

    fn shared(&self, a: &[Selection], b: &[Selection]) -> Vec<Selection> {
        let mut out: Vec<Selection> = vec![];
        for x in a {
            for y in b {
                if !self.meet(x, y) {
                    continue;
                }
                let mut s = if x.is_whole() { y.clone() } else { x.clone() };
                // A virtual passage: its id must not be taken for a stored one.
                s.id = format!("{}&{}", x.id, y.id);
                if let (Some(p), Some(q)) = (x.text(), y.text()) {
                    (s.start, s.end) = (Some(p.0.max(q.0) as i64), Some(p.1.min(q.1) as i64));
                } else if let (Some(p), Some(q)) = (x.region(), y.region()) {
                    (s.x1, s.y1, s.x2, s.y2) = (Some(p.1.max(q.1)), Some(p.2.max(q.2)), Some(p.3.min(q.3)), Some(p.4.min(q.4)));
                } else if let (Some(p), Some(q)) = (x.time(), y.time()) {
                    (s.t1, s.t2) = (Some(p.0.max(q.0)), Some(p.1.min(q.1)));
                }
                if !out.iter().any(|o| o.text() == s.text() && o.region() == s.region() && o.time() == s.time() && o.is_whole() == s.is_whole()) {
                    out.push(s);
                }
            }
        }
        out
    }
}

fn user_ok(c: &Coding, f: &Filter) -> bool {
    f.users.is_empty() || c.user_id.as_ref().is_some_and(|u| f.users.contains(u))
}
fn quote_code(c: &Coding) -> QuoteCode {
    QuoteCode { coding_id: c.id.clone(), code_id: c.code_id.clone(), user_id: c.user_id.clone(), example: c.example }
}

/// Compares as numbers when both sides are numbers, else as text. ISO dates sort as text.
pub fn test_value(value: Option<&str>, t: &AttributeTest) -> bool {
    let v = value.unwrap_or("").trim();
    let order = || match (v.replace(',', ".").parse::<f64>(), t.value.trim().replace(',', ".").parse::<f64>()) {
        (Ok(a), Ok(b)) => a.partial_cmp(&b),
        _ => Some(v.to_lowercase().cmp(&t.value.trim().to_lowercase())),
    };
    match t.op.as_str() {
        "empty" => v.is_empty(),
        "isNot" => order() != Some(std::cmp::Ordering::Equal),
        "contains" => !v.is_empty() && v.to_lowercase().contains(&t.value.trim().to_lowercase()),
        "atLeast" => !v.is_empty() && order().is_some_and(|o| o.is_ge()),
        "atMost" => !v.is_empty() && order().is_some_and(|o| o.is_le()),
        _ => !v.is_empty() && order() == Some(std::cmp::Ordering::Equal),
    }
}

// ---------------------------------------------------------------- tables

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MatrixQuery {
    pub codes: Vec<String>,
    /// cases, sources, groups, users, or the id of an attribute
    pub by: String,
    /// quotes, words or sources
    pub measure: String,
    pub subcodes: bool,
    pub filter: Filter,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Column {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Matrix {
    pub columns: Vec<Column>,
    pub rows: Vec<MatrixRow>,
}
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MatrixRow {
    pub code_id: String,
    pub cells: Vec<u64>,
    /// Each quote once, even when it falls in several columns.
    pub total: u64,
}

impl Ctx<'_> {
    pub fn matrix(&self, q: &MatrixQuery) -> Matrix {
        let w = self.w;
        let columns: Vec<Column> = match q.by.as_str() {
            "cases" => w.cases.iter().map(|c| Column { id: c.id.clone(), name: c.name.clone() }).collect(),
            "sources" => w.sources.iter().filter(|s| self.source_ok(&s.id, &q.filter)).map(|c| Column { id: c.id.clone(), name: c.name.clone() }).collect(),
            "groups" => w.sets.iter().filter(|s| s.kind == "group").map(|c| Column { id: c.id.clone(), name: c.name.clone() }).collect(),
            "users" => w.users.iter().map(|c| Column { id: c.id.clone(), name: c.name.clone() }).collect(),
            attribute => {
                let mut v: Vec<&str> = w.values.iter().filter(|v| v.attribute_id == attribute).map(|v| v.value.trim()).filter(|v| !v.is_empty()).collect();
                v.sort_by(|a, b| match (a.parse::<f64>(), b.parse::<f64>()) {
                    (Ok(x), Ok(y)) => x.total_cmp(&y),
                    _ => a.to_lowercase().cmp(&b.to_lowercase()),
                });
                v.dedup();
                v.into_iter().map(|v| Column { id: v.into(), name: v.into() }).collect()
            }
        };
        // Each cell asks the same question a click on it asks.
        let narrowed: Vec<Filter> = columns
            .iter()
            .map(|c| {
                let mut f = q.filter.clone();
                match q.by.as_str() {
                    "cases" => f.cases = vec![c.id.clone()],
                    "sources" => f.sources = vec![c.id.clone()],
                    "groups" => f.groups = vec![c.id.clone()],
                    "users" => f.users = vec![c.id.clone()],
                    a => f.attributes.push(AttributeTest { attribute: a.into(), op: "is".into(), value: c.id.clone() }),
                }
                f
            })
            .collect();
        // Limits already chosen for the same field stay in force.
        let allowed = |c: &Column| match q.by.as_str() {
            "cases" => q.filter.cases.is_empty() || q.filter.cases.contains(&c.id),
            "groups" => q.filter.groups.is_empty() || q.filter.groups.contains(&c.id),
            "users" => q.filter.users.is_empty() || q.filter.users.contains(&c.id),
            _ => true,
        };
        let rows = q
            .codes
            .iter()
            .map(|code| {
                let set = self.expand(std::slice::from_ref(code), q.subcodes);
                let hits: Vec<&Selection> = w.selections.iter().filter(|s| self.coded_by(s, &set, &q.filter)).collect();
                let measure = |f: &Filter| {
                    let hits = hits.iter().filter(|s| self.coded_by(s, &set, f) && self.ok(s, f));
                    match q.measure.as_str() {
                        "sources" => hits.map(|s| s.source_id.as_str()).collect::<HashSet<_>>().len() as u64,
                        "words" => hits.filter_map(|s| Some(self.docs.get(&s.source_id)?.slice(s.text()?.0, s.text()?.1).unicode_words().count() as u64)).sum(),
                        _ => hits.count() as u64,
                    }
                };
                MatrixRow {
                    code_id: code.clone(),
                    cells: columns.iter().zip(&narrowed).map(|(c, f)| if allowed(c) { measure(f) } else { 0 }).collect(),
                    total: measure(&q.filter),
                }
            })
            .collect();
        Matrix { columns, rows }
    }

    /// How often each pair of codes shares a passage. Symmetric, with the number of quotes
    /// of each code on the diagonal.
    pub fn together(&self, codes: &[String], subcodes: bool, f: &Filter) -> Together {
        let sets: Vec<HashSet<&str>> = codes.iter().map(|c| self.expand(std::slice::from_ref(c), subcodes)).collect();
        let n = codes.len();
        let mut counts = vec![vec![0u64; n]; n];
        let mut length = vec![vec![0u64; n]; n];
        for (src, list) in &self.by_source {
            if !self.source_ok(src, f) {
                continue;
            }
            let own: Vec<Vec<&Selection>> = sets.iter().map(|s| list.iter().copied().filter(|x| self.coded_by(x, s, f)).collect()).collect();
            let joined: Vec<Vec<Selection>> = own.iter().map(|l| self.stretches(l)).collect();
            for i in 0..n {
                let kept: Vec<_> = own[i].iter().filter(|s| self.ok(s, f)).collect();
                counts[i][i] += kept.len() as u64;
                length[i][i] += span(joined[i].iter().filter(|s| self.ok(s, f)));
                for j in 0..i {
                    if joined[i].is_empty() || joined[j].is_empty() {
                        continue;
                    }
                    let both: Vec<Selection> = self.shared(&joined[i], &joined[j]).into_iter().filter(|s| self.ok(s, f)).collect();
                    counts[i][j] += both.len() as u64;
                    length[i][j] += span(both.iter());
                }
            }
        }
        let mut share = vec![vec![0.0; n]; n];
        for i in 0..n {
            for j in 0..i {
                counts[j][i] = counts[i][j];
                let union = (length[i][i] + length[j][j]).saturating_sub(length[i][j]);
                let v = if union == 0 { 0.0 } else { length[i][j] as f64 / union as f64 };
                (share[i][j], share[j][i]) = (v, v);
            }
        }
        Together { counts, share }
    }
}

fn span<'s>(list: impl Iterator<Item = &'s Selection>) -> u64 {
    list.filter_map(Selection::text).map(|(a, b)| (b - a) as u64).sum()
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Together {
    pub counts: Vec<Vec<u64>>,
    /// Shared text divided by all text under either code, 0 to 1.
    pub share: Vec<Vec<f64>>,
}

// ---------------------------------------------------------------- words

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WordQuery {
    /// Only words inside quotes with these codes. Empty means whole texts.
    pub codes: Vec<String>,
    pub subcodes: bool,
    pub filter: Filter,
    pub min_length: usize,
    pub languages: Vec<String>,
    pub ignore: Vec<String>,
    pub skip_speakers: bool,
    pub numbers: bool,
    pub limit: usize,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WordRow {
    pub word: String,
    pub count: u64,
    pub sources: u64,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Words {
    /// Every word in range, before the stop list.
    pub total: u64,
    pub different: u64,
    pub rows: Vec<WordRow>,
}

impl Ctx<'_> {
    /// The stretches of each source that a word query looks at.
    pub fn scope(&self, codes: &[String], subcodes: bool, f: &Filter) -> Vec<(&str, Vec<(usize, usize)>)> {
        let any = self.expand(codes, subcodes);
        let narrow = !codes.is_empty() || !f.cases.is_empty() || !f.attributes.is_empty() || !f.users.is_empty();
        let mut out = vec![];
        for s in &self.w.sources {
            let Some(d) = self.docs.get(&s.id).filter(|_| self.source_ok(&s.id, f)) else { continue };
            if !narrow {
                out.push((s.id.as_str(), vec![(0, d.idx.len)]));
                continue;
            }
            let list = self.by_source.get(s.id.as_str()).map_or(&[][..], Vec::as_slice);
            let coded = !codes.is_empty() || !f.users.is_empty();
            let ranges = if coded {
                let hits: Vec<&Selection> = list.iter().copied().filter(|x| (codes.is_empty() || !any.is_empty()) && self.coded_by(x, &any, f) && self.ok(x, f)).collect();
                self.stretches(&hits).iter().filter_map(Selection::text).collect()
            } else {
                // Case and attribute limits without a code: the parts that belong to the case.
                let whole = Selection { source_id: s.id.clone(), id: "whole".into(), ..Default::default() };
                let mut parts: Vec<Selection> = vec![];
                for l in self.links.get(s.id.as_str()).into_iter().flatten() {
                    let part = match &l.selection_id {
                        None => whole.clone(),
                        Some(x) => match self.selections.get(x.as_str()) {
                            Some(x) => (*x).clone(),
                            None => continue,
                        },
                    };
                    let case = [l.case_id.clone()];
                    let wanted = f.cases.is_empty() || f.cases.contains(&l.case_id);
                    if wanted && f.attributes.iter().all(|t| self.passes(t, Some(&case[0]), &s.id)) {
                        parts.push(part);
                    }
                }
                if parts.is_empty() && f.cases.is_empty() && !self.links.contains_key(s.id.as_str()) && f.attributes.iter().all(|t| self.passes(t, None, &s.id)) {
                    parts.push(whole);
                }
                if parts.iter().any(Selection::is_whole) {
                    vec![(0, d.idx.len)]
                } else {
                    self.stretches(&parts.iter().collect::<Vec<_>>()).iter().filter_map(Selection::text).collect()
                }
            };
            if !ranges.is_empty() {
                out.push((s.id.as_str(), ranges));
            }
        }
        out
    }

    pub fn words(&self, q: &WordQuery) -> Words {
        let mut stop: HashSet<String> = q.ignore.iter().map(|w| w.trim().to_lowercase()).filter(|w| !w.is_empty()).collect();
        for l in &q.languages {
            stop.extend(super::search::stop_words(l).split_whitespace().map(str::to_string));
        }
        let mut counts: HashMap<String, (u64, u64)> = HashMap::new();
        let mut total = 0;
        for (source, ranges) in self.scope(&q.codes, q.subcodes, &q.filter) {
            let Some(d) = self.docs.get(source) else { continue };
            let mut here: HashMap<String, u64> = HashMap::new();
            for (a, b) in ranges {
                let at_line_start = a == 0 || d.slice(a - 1, a) == "\n";
                for (i, line) in d.slice(a, b).split('\n').enumerate() {
                    let skip = if q.skip_speakers && (i > 0 || at_line_start) { super::subtitles::speaker(line).unwrap_or(0) } else { 0 };
                    let from = line.char_indices().nth(skip).map_or(if skip > 0 { line.len() } else { 0 }, |x| x.0);
                    for w in line[from..].unicode_words() {
                        total += 1;
                        // Both apostrophes mean the same word.
                        let w = w.to_lowercase().replace('’', "'");
                        if w.chars().count() < q.min_length.max(1) || stop.contains(&w) || (!q.numbers && w.chars().all(|c| c.is_numeric() || c == '.' || c == ',')) {
                            continue;
                        }
                        *here.entry(w).or_default() += 1;
                    }
                }
            }
            for (w, n) in here {
                let e = counts.entry(w).or_default();
                e.0 += n;
                e.1 += 1;
            }
        }
        let different = counts.len() as u64;
        let mut rows: Vec<WordRow> = counts.into_iter().map(|(word, (count, sources))| WordRow { word, count, sources }).collect();
        rows.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.word.cmp(&b.word)));
        rows.truncate(if q.limit == 0 { 500 } else { q.limit });
        Words { total, different, rows }
    }

    /// Quotes of each theme, and how strongly each code pulls towards it.
    pub fn theme_counts(&self, f: &Filter) -> BTreeMap<String, u64> {
        self.w
            .codes
            .iter()
            .map(|c| {
                let one: HashSet<&str> = HashSet::from([c.id.as_str()]);
                (c.id.clone(), self.w.selections.iter().filter(|s| self.coded_by(s, &one, f) && self.ok(s, f)).count() as u64)
            })
            .collect()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Codes are single letters. `spans` gives code, coder, source, start, end.
    pub fn small(spans: &[(&str, &str, &str, i64, i64)]) -> (Whole, HashMap<String, Arc<Doc>>) {
        let text = "Ana: I like the workshop.\nBen: The tools are old but good.\nAna: Old tools teach patience.";
        let mut w = Whole::default();
        for u in ["u1", "u2"] {
            w.users.push(User { id: u.into(), name: u.into(), initials: u.into() });
        }
        for (i, c) in ["a", "b", "c", "d"].iter().enumerate() {
            let parent = (*c == "d").then(|| "a".to_string());
            w.codes.push(Code { id: c.to_string(), name: c.to_string(), sort: i as f64, parent_id: parent, codable: true, ..Default::default() });
        }
        let mut docs = HashMap::new();
        for s in ["s1", "s2"] {
            w.sources.push(Source { id: s.into(), kind: "text".into(), name: s.into(), ..Default::default() });
            w.bodies.insert(s.into(), SourceBody::default());
            docs.insert(s.to_string(), Doc::new(text.into()));
        }
        for (i, (c, u, s, a, b)) in spans.iter().enumerate() {
            let id = format!("x{i}");
            w.selections.push(Selection { id: id.clone(), source_id: s.to_string(), start: Some(*a), end: Some(*b), ..Default::default() });
            w.codings.push(Coding { id: format!("k{i}"), selection_id: id, code_id: c.to_string(), user_id: Some(u.to_string()), ..Default::default() });
        }
        (w, docs)
    }
    fn ids(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn and_or_not_near() {
        let (w, docs) = small(&[("a", "u1", "s1", 5, 24), ("b", "u1", "s1", 12, 24), ("b", "u1", "s1", 31, 57), ("c", "u1", "s1", 63, 90), ("d", "u1", "s2", 5, 24)]);
        let c = Ctx::new(&w, &docs);
        let run = |q: Query| c.retrieve(&q).iter().map(|q| q.selection_id.clone()).collect::<Vec<_>>();
        assert_eq!(run(Query { any: ids(&["a", "c"]), ..Default::default() }), ["x0", "x3"]);
        assert_eq!(run(Query { any: ids(&["a"]), subcodes: true, ..Default::default() }), ["x0", "x4"]);
        assert_eq!(run(Query { any: ids(&["b"]), all: ids(&["a"]), ..Default::default() }), ["x1"]);
        assert_eq!(run(Query { any: ids(&["b"]), none: ids(&["a"]), ..Default::default() }), ["x2"]);
        assert_eq!(run(Query { any: ids(&["b"]), near: ids(&["c"]), near_by: "words".into(), near_words: 2, ..Default::default() }), ["x2"]);
        assert_eq!(run(Query { any: ids(&["b"]), near: ids(&["c"]), near_by: "line".into(), ..Default::default() }), Vec::<String>::new());
        assert_eq!(run(Query { any: ids(&["b"]), near: ids(&["c"]), near_by: "source".into(), ..Default::default() }), ["x1", "x2"]);
        assert_eq!(run(Query { any: ids(&["gone"]), ..Default::default() }), Vec::<String>::new());
        assert_eq!(run(Query { any: ids(&["b"]), text: "OLD".into(), ..Default::default() }), ["x2"]);
        let shared = c.retrieve(&Query { any: ids(&["a"]), all: ids(&["b"]), shared: true, ..Default::default() });
        assert_eq!(shared.len(), 1);
        assert_eq!((shared[0].text.as_str(), shared[0].codes.len()), ("the workshop", 2));
    }

    #[test]
    fn cases_attributes_and_matrix_agree_with_retrieval() {
        let (mut w, docs) = small(&[("a", "u1", "s1", 5, 24), ("a", "u2", "s1", 31, 57), ("a", "u1", "s2", 5, 24), ("b", "u1", "s2", 5, 24)]);
        w.selections.push(Selection { id: "ana".into(), source_id: "s1".into(), start: Some(0), end: Some(25), ..Default::default() });
        for (c, s, sel) in [("ana", "s1", Some("ana")), ("ben", "s1", Some("x1")), ("cat", "s2", None)] {
            w.cases.push(Case { id: c.into(), name: c.into(), ..Default::default() });
            w.case_links.push(CaseLink { id: c.into(), case_id: c.into(), source_id: s.into(), selection_id: sel.map(Into::into) });
        }
        w.attributes.push(Attribute { id: "age".into(), name: "Age".into(), kind: "Integer".into(), ..Default::default() });
        for (c, v) in [("ana", "9"), ("ben", "41"), ("cat", "41")] {
            w.values.push(Value { attribute_id: "age".into(), target_kind: "case".into(), target_id: c.into(), value: v.into() });
        }
        let c = Ctx::new(&w, &docs);
        for by in ["cases", "sources", "users", "age"] {
            let m = c.matrix(&MatrixQuery { codes: ids(&["a", "b"]), by: by.into(), ..Default::default() });
            for row in &m.rows {
                for (col, n) in m.columns.iter().zip(&row.cells) {
                    let mut f = Filter::default();
                    match by {
                        "cases" => f.cases = vec![col.id.clone()],
                        "sources" => f.sources = vec![col.id.clone()],
                        "users" => f.users = vec![col.id.clone()],
                        _ => f.attributes = vec![AttributeTest { attribute: "age".into(), op: "is".into(), value: col.id.clone() }],
                    }
                    let q = Query { any: vec![row.code_id.clone()], filter: f, ..Default::default() };
                    assert_eq!(c.retrieve(&q).len() as u64, *n, "{by} {} {}", row.code_id, col.name);
                }
            }
            if by == "age" {
                assert_eq!(m.columns.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["9", "41"]);
                assert_eq!(m.rows[0].cells, [1, 2]);
            }
        }
        let older = |op: &str| AttributeTest { attribute: "age".into(), op: op.into(), value: "10".into() };
        assert!(test_value(Some("9"), &older("atMost")) && !test_value(Some("9"), &older("atLeast")) && !test_value(None, &older("atMost")));
        assert!(test_value(None, &older("isNot")) && test_value(Some("10.0"), &older("is")));
    }

    #[test]
    fn together_counts_shared_places_once() {
        // Two overlapping passages of `a` meet one of `b`: that is one place, not two.
        let (w, docs) = small(&[("a", "u1", "s1", 0, 10), ("a", "u2", "s1", 5, 20), ("b", "u1", "s1", 8, 30)]);
        let c = Ctx::new(&w, &docs);
        let t = c.together(&ids(&["a", "b", "c"]), false, &Filter::default());
        assert_eq!(t.counts, [[2, 1, 0], [1, 1, 0], [0, 0, 0]]);
        assert!((t.share[0][1] - 12.0 / 30.0).abs() < 1e-9);
        let q = Query { any: ids(&["a"]), all: ids(&["b"]), shared: true, ..Default::default() };
        assert_eq!(c.retrieve(&q).len(), 1);
    }

    #[test]
    fn word_counts() {
        let (w, docs) = small(&[("a", "u1", "s1", 31, 57)]);
        let c = Ctx::new(&w, &docs);
        let all = c.words(&WordQuery { min_length: 1, skip_speakers: true, ..Default::default() });
        let n = |r: &Words, w: &str| r.rows.iter().find(|x| x.word == w).map(|x| (x.count, x.sources));
        assert_eq!((n(&all, "tools"), n(&all, "old"), n(&all, "ana")), (Some((4, 2)), Some((4, 2)), None));
        let coded = c.words(&WordQuery { codes: ids(&["a"]), min_length: 4, languages: vec!["en".into()], ..Default::default() });
        assert_eq!(coded.total, 6);
        assert_eq!(coded.rows.iter().map(|r| r.word.as_str()).collect::<Vec<_>>(), ["good", "tools"]);
    }
}
