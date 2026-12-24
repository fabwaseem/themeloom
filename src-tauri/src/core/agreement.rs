// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! How far two coders agree: percent agreement and Cohen's kappa.
//!
//! For one code, every unit of text is a yes or no decision by each coder:
//!
//! |            | B: coded | B: not |
//! |------------|----------|--------|
//! | A: coded   | both     | only A |
//! | A: not     | only B   | neither|
//!
//! observed = (both + neither) / n
//! chance   = (A coded × B coded + A not × B not) / n²
//! kappa    = (observed − chance) / (1 − chance)          (Cohen 1960)
use super::analysis::{Ctx, Filter};
use super::model::*;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, Clone, Copy, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    pub both: u64,
    pub only_a: u64,
    pub only_b: u64,
    pub neither: u64,
}

#[derive(Debug, Clone, Copy, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Agreement {
    #[serde(flatten)]
    pub counts: Counts,
    pub n: u64,
    pub observed: f64,
    pub chance: f64,
    /// `None` when chance agreement is complete, because the formula then divides by zero.
    pub kappa: Option<f64>,
}

impl Counts {
    pub fn add(&mut self, o: Self) {
        self.both += o.both;
        self.only_a += o.only_a;
        self.only_b += o.only_b;
        self.neither += o.neither;
    }
    pub fn agreement(self) -> Agreement {
        let n = self.both + self.only_a + self.only_b + self.neither;
        if n == 0 {
            return Agreement::default();
        }
        let t = n as f64;
        let a = (self.both + self.only_a) as f64 / t;
        let b = (self.both + self.only_b) as f64 / t;
        let observed = (self.both + self.neither) as f64 / t;
        let chance = a * b + (1.0 - a) * (1.0 - b);
        // Decided on whole numbers, so rounding cannot invent a result.
        let same = |x: u64, y: u64| (x == 0 && y == 0) || (x == n && y == n);
        let fixed = same(self.both + self.only_a, self.both + self.only_b);
        Agreement { counts: self, n, observed, chance, kappa: (!fixed).then(|| (observed - chance) / (1.0 - chance)) }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AgreementQuery {
    pub a: String,
    pub b: String,
    pub codes: Vec<String>,
    /// character, sentence or line
    pub unit: String,
    pub subcodes: bool,
    /// Leave out sources that only one of the two has coded.
    pub both_only: bool,
    pub filter: Filter,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgreementRow {
    pub code_id: String,
    pub all: Agreement,
    pub sources: Vec<SourceAgreement>,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceAgreement {
    pub source_id: String,
    pub result: Agreement,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    pub rows: Vec<AgreementRow>,
    /// All decisions on all codes added up.
    pub pooled: Agreement,
    /// Mean of the kappas that exist, one per code.
    pub mean_kappa: Option<f64>,
    pub sources: Vec<String>,
    /// Sources left out because only one coder worked on them.
    pub skipped: Vec<String>,
    /// Pictures and recordings without text. Their pixels and seconds cannot be added to
    /// letters or sentences, so they have results of their own and no part in the sums.
    pub apart: Vec<String>,
}

type Ranges = Vec<(u64, u64)>;

fn join(mut v: Ranges) -> Ranges {
    v.retain(|r| r.0 < r.1);
    v.sort_unstable();
    let mut out: Ranges = vec![];
    for r in v {
        match out.last_mut() {
            Some(l) if l.1 >= r.0 => l.1 = l.1.max(r.1),
            _ => out.push(r),
        }
    }
    out
}
fn total(v: &Ranges) -> u64 {
    v.iter().map(|r| r.1 - r.0).sum()
}
fn shared(a: &Ranges, b: &Ranges) -> u64 {
    let (mut i, mut j, mut n) = (0, 0, 0);
    while i < a.len() && j < b.len() {
        n += a[i].1.min(b[j].1).saturating_sub(a[i].0.max(b[j].0));
        if a[i].1 < b[j].1 { i += 1 } else { j += 1 }
    }
    n
}

/// Every position from 0 to `n` is a unit.
fn by_length(a: Ranges, b: Ranges, n: u64) -> Counts {
    let (a, b) = (join(a), join(b));
    let both = shared(&a, &b);
    let (ta, tb) = (total(&a).min(n), total(&b).min(n));
    Counts { both, only_a: ta - both, only_b: tb - both, neither: n - (ta + tb - both) }
}

/// Each unit counts as coded when any of it is coded.
fn by_unit(units: &Ranges, a: Ranges, b: Ranges) -> Counts {
    let (a, b) = (join(a), join(b));
    let hit = |v: &Ranges, u: &(u64, u64)| {
        let i = v.partition_point(|r| r.1 <= u.0);
        v.get(i).is_some_and(|r| r.0 < u.1)
    };
    let mut c = Counts::default();
    for u in units {
        match (hit(&a, u), hit(&b, u)) {
            (true, true) => c.both += 1,
            (true, false) => c.only_a += 1,
            (false, true) => c.only_b += 1,
            _ => c.neither += 1,
        }
    }
    c
}

#[allow(clippy::explicit_counter_loop)] // `at` counts characters, not lines.
/// Sentences or lines without the space around them.
fn units(text: &str, unit: &str) -> Ranges {
    let mut out = vec![];
    let mut at = 0u64;
    for line in text.split('\n') {
        let mut put = |s: &str| {
            let n = s.chars().count() as u64;
            let lead = s.chars().take_while(|c| c.is_whitespace()).count() as u64;
            let body = s.trim().chars().count() as u64;
            if body > 0 {
                out.push((at + lead, at + lead + body));
            }
            at += n;
        };
        if unit == "sentence" {
            line.split_sentence_bounds().for_each(&mut put);
        } else {
            put(line);
        }
        at += 1;
    }
    out
}

/// Area of overlapping rectangles in whole pixels, by cutting the page along every edge.
fn areas(a: &[[i64; 4]], b: &[[i64; 4]], whole: i64) -> Counts {
    let mut xs: Vec<i64> = a.iter().chain(b).flat_map(|r| [r[0], r[2]]).collect();
    let mut ys: Vec<i64> = a.iter().chain(b).flat_map(|r| [r[1], r[3]]).collect();
    xs.sort_unstable();
    xs.dedup();
    ys.sort_unstable();
    ys.dedup();
    let mut c = Counts::default();
    for x in xs.windows(2) {
        for y in ys.windows(2) {
            let inside = |v: &[[i64; 4]]| v.iter().any(|r| r[0] <= x[0] && r[2] >= x[1] && r[1] <= y[0] && r[3] >= y[1]);
            let size = ((x[1] - x[0]) * (y[1] - y[0])) as u64;
            match (inside(a), inside(b)) {
                (true, true) => c.both += size,
                (true, false) => c.only_a += size,
                (false, true) => c.only_b += size,
                _ => {}
            }
        }
    }
    c.neither = (whole.max(0) as u64).saturating_sub(c.both + c.only_a + c.only_b);
    c
}

impl Ctx<'_> {
    pub fn compare(&self, q: &AgreementQuery) -> Comparison {
        let coded = |user: &str| {
            let sel: HashSet<&str> = self.w.codings.iter().filter(|c| c.user_id.as_deref() == Some(user)).map(|c| c.selection_id.as_str()).collect();
            self.w.selections.iter().filter(|s| sel.contains(s.id.as_str())).map(|s| s.source_id.as_str()).collect::<HashSet<_>>()
        };
        let (ca, cb) = (coded(&q.a), coded(&q.b));
        let (mut sources, mut skipped) = (vec![], vec![]);
        for s in self.w.sources.iter().filter(|s| self.source_ok(&s.id, &q.filter)) {
            let (x, y) = (ca.contains(s.id.as_str()), cb.contains(s.id.as_str()));
            if x && y || (!q.both_only && (x || y)) {
                sources.push(s);
            } else if x || y {
                skipped.push(s.id.clone());
            }
        }
        let texts: Vec<Option<Ranges>> = sources
            .iter()
            .map(|s| self.docs.get(&s.id).filter(|_| matches!(q.unit.as_str(), "sentence" | "line")).map(|d| units(&d.text, &q.unit)))
            .collect();
        // Only one kind of unit is ever summed: text where there is any.
        let len = |s: &Source| self.docs.get(&s.id).map_or(0, |d| d.idx.len);
        let kind = |s: &Source| if len(s) > 0 { "text".to_string() } else { s.kind.clone() };
        let basis = if sources.iter().any(|s| len(s) > 0) { "text".to_string() } else { sources.first().map(|s| kind(s)).unwrap_or_default() };
        let apart: Vec<String> = sources.iter().filter(|s| kind(s) != basis).map(|s| s.id.clone()).collect();
        let mut rows = vec![];
        let mut pooled = Counts::default();
        for code in &q.codes {
            let set = self.expand(std::slice::from_ref(code), q.subcodes);
            let mine = |user: &str| {
                let ids: HashSet<&str> =
                    self.w.codings.iter().filter(|c| c.user_id.as_deref() == Some(user) && set.contains(c.code_id.as_str())).map(|c| c.selection_id.as_str()).collect();
                self.w.selections.iter().filter(|s| ids.contains(s.id.as_str())).collect::<Vec<_>>()
            };
            let (a, b) = (mine(&q.a), mine(&q.b));
            let mut sum = Counts::default();
            let mut list = vec![];
            for (s, units) in sources.iter().zip(&texts) {
                let pick = |v: &[&Selection]| v.iter().copied().filter(|x| x.source_id == s.id).cloned().collect::<Vec<_>>();
                let c = self.one(s, units.as_ref(), &pick(&a), &pick(&b), len(s));
                if kind(s) == basis {
                    sum.add(c);
                }
                list.push(SourceAgreement { source_id: s.id.clone(), result: c.agreement() });
            }
            pooled.add(sum);
            rows.push(AgreementRow { code_id: code.clone(), all: sum.agreement(), sources: list });
        }
        let kappas: Vec<f64> = rows.iter().filter_map(|r| r.all.kappa).collect();
        Comparison {
            mean_kappa: (!kappas.is_empty()).then(|| kappas.iter().sum::<f64>() / kappas.len() as f64),
            rows,
            pooled: pooled.agreement(),
            sources: sources.iter().map(|s| s.id.clone()).collect(),
            skipped,
            apart,
        }
    }

    fn one(&self, s: &Source, units: Option<&Ranges>, a: &[Selection], b: &[Selection], len: usize) -> Counts {
        let mut c = Counts::default();
        if len > 0 {
            let whole = |v: &[Selection]| v.iter().any(Selection::is_whole);
            let text = |v: &[Selection]| -> Ranges {
                if whole(v) {
                    return vec![(0, len as u64)];
                }
                v.iter().filter_map(Selection::text).map(|(x, y)| (x as u64, y as u64)).collect()
            };
            return match units {
                Some(u) => by_unit(u, text(a), text(b)),
                None => by_length(text(a), text(b), len as u64),
            };
        }
        let timed = |v: &[Selection]| v.iter().filter(|x| x.text().is_none()).filter_map(Selection::time).map(|t| (t.0.max(0) as u64, t.1.max(0) as u64)).collect::<Ranges>();
        let (ta, tb) = (timed(a), timed(b));
        // Without a transcript, time is compared in tenths of a second.
        if let Some(ms) = s.duration_ms {
            let tenth = |v: Ranges| v.into_iter().map(|r| (r.0 / 100, r.1.div_ceil(100))).collect::<Ranges>();
            c.add(by_length(tenth(ta), tenth(tb), ms.max(0).div_euclid(100) as u64 + 1));
        }
        if let (Some(w), Some(h), "image") = (s.width, s.height, s.kind.as_str()) {
            let rects = |v: &[Selection]| {
                v.iter()
                    .filter_map(Selection::region)
                    .map(|r| [r.1.max(0.0) as i64, r.2.max(0.0) as i64, (r.3 as i64).min(w), (r.4 as i64).min(h)])
                    .collect::<Vec<_>>()
            };
            c.add(areas(&rects(a), &rects(b), w * h));
        }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::super::analysis::tests::small;
    use super::*;

    fn of(both: u64, only_a: u64, only_b: u64, neither: u64) -> Agreement {
        Counts { both, only_a, only_b, neither }.agreement()
    }
    fn near(a: f64, b: f64, by: f64) {
        assert!((a - b).abs() < by, "{a} is not {b}");
    }

    /// Published worked examples. Sources are listed in docs/KAPPA.md.
    #[test]
    fn published_examples() {
        // Wikipedia, "Cohen's kappa", simple example: 50 grant proposals.
        let r = of(20, 5, 10, 15);
        near(r.observed, 0.70, 1e-12);
        near(r.chance, 0.50, 1e-12);
        near(r.kappa.unwrap(), 0.40, 1e-12);
        // Same page, "Same percentages but different numbers".
        near(of(45, 15, 25, 15).kappa.unwrap(), 0.1304, 5e-5);
        near(of(25, 35, 5, 35).kappa.unwrap(), 0.2593, 5e-5);
        // Feinstein and Cicchetti (1990): high agreement with low kappa.
        near(of(80, 10, 5, 5).kappa.unwrap(), 0.3182, 5e-5);
        near(of(40, 9, 6, 45).kappa.unwrap(), 0.70, 5e-3);
    }

    #[test]
    fn limits() {
        assert_eq!(of(0, 0, 0, 90).kappa, None);
        assert_eq!(of(90, 0, 0, 0).kappa, None);
        assert_eq!(of(0, 0, 0, 0), Agreement::default());
        near(of(10, 0, 0, 30).kappa.unwrap(), 1.0, 1e-12);
        near(of(0, 20, 20, 0).kappa.unwrap(), -1.0, 1e-12);
        near(of(0, 0, 10, 30).kappa.unwrap(), 0.0, 1e-12);
    }

    /// Counting by ranges must equal looking at every character.
    #[test]
    fn ranges_match_a_count_by_hand() {
        let mut seed = 7u64;
        let mut rnd = |n: u64| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) % n
        };
        for _ in 0..3000 {
            let n = 1 + rnd(80);
            let mut make = || (0..rnd(4)).map(|_| { let a = rnd(n); (a, a + 1 + rnd(n - a)) }).collect::<Ranges>();
            let (a, b) = (make(), make());
            let on = |v: &Ranges, i: u64| v.iter().any(|r| i >= r.0 && i < r.1);
            let mut c = Counts::default();
            for i in 0..n {
                match (on(&a, i), on(&b, i)) {
                    (true, true) => c.both += 1,
                    (true, false) => c.only_a += 1,
                    (false, true) => c.only_b += 1,
                    _ => c.neither += 1,
                }
            }
            assert_eq!(by_length(a.clone(), b.clone(), n), c);
            let units: Ranges = (0..n).map(|i| (i, i + 1)).collect();
            assert_eq!(by_unit(&units, a, b), c);
        }
    }

    #[test]
    fn compares_projects_by_character_sentence_and_line() {
        let (w, docs) = small(&[("a", "u1", "s1", 0, 25), ("a", "u2", "s1", 0, 57), ("b", "u1", "s2", 0, 5)]);
        let c = Ctx::new(&w, &docs);
        let q = |unit: &str, both| AgreementQuery { a: "u1".into(), b: "u2".into(), codes: vec!["a".into()], unit: unit.into(), both_only: both, ..Default::default() };
        let r = c.compare(&q("character", true));
        assert_eq!((r.sources.len(), r.skipped.len()), (1, 1));
        let n = docs["s1"].idx.len as u64;
        assert_eq!(r.pooled.counts, Counts { both: 25, only_a: 0, only_b: 32, neither: n - 57 });
        assert_eq!(c.compare(&q("line", true)).pooled.counts, Counts { both: 1, only_a: 0, only_b: 1, neither: 1 });
        assert_eq!(c.compare(&q("sentence", false)).pooled.n, 6);
    }

    #[test]
    fn the_worked_example_in_the_documents() {
        let r = of(20, 5, 10, 65);
        near(r.observed, 0.85, 1e-12);
        near(r.chance, 0.60, 1e-12);
        near(r.kappa.unwrap(), 0.625, 1e-12);
    }
    #[test]
    fn pictures_are_never_added_to_letters() {
        let (mut w, docs) = small(&[("a", "u1", "s1", 0, 25), ("a", "u2", "s1", 0, 57)]);
        let c = |w: &Whole| {
            let q = AgreementQuery { a: "u1".into(), b: "u2".into(), codes: vec!["a".into()], ..Default::default() };
            Ctx::new(w, &docs).compare(&q)
        };
        let before = c(&w).pooled;
        w.sources.push(Source { id: "pic".into(), kind: "image".into(), width: Some(4000), height: Some(3000), ..Default::default() });
        for (user, x) in [("u1", 100.0), ("u2", 50.0)] {
            w.selections.push(Selection { id: format!("p{user}"), source_id: "pic".into(), x1: Some(0.0), y1: Some(0.0), x2: Some(x), y2: Some(10.0), ..Default::default() });
            w.codings.push(Coding { id: format!("c{user}"), code_id: "a".into(), selection_id: format!("p{user}"), user_id: Some(user.into()), ..Default::default() });
        }
        let r = c(&w);
        assert_eq!(r.pooled, before);
        assert_eq!(r.apart, vec!["pic".to_string()]);
        let pic = r.rows[0].sources.iter().find(|s| s.source_id == "pic").unwrap();
        assert_eq!((pic.result.counts.both, pic.result.counts.only_a), (500, 500));
    }
    #[test]
    fn picture_areas() {
        let c = areas(&[[0, 0, 10, 10]], &[[5, 5, 15, 15], [5, 5, 8, 8]], 400);
        assert_eq!(c, Counts { both: 25, only_a: 75, only_b: 75, neither: 225 });
    }
}
