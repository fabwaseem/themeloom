// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! From a finding back to its quotes, their codes and the decisions behind them.
use super::analysis::{Ctx, Filter, Query, Quote};
use super::model::*;
use serde::Serialize;
use std::collections::{HashMap, HashSet};

/// One code on a quote: who gave it, when, and what it was called before.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Coded {
    pub code_id: String,
    pub by: String,
    pub at: String,
    pub earlier: Vec<Earlier>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Weighed {
    pub evidence: Evidence,
    pub quote: Quote,
    /// The text was edited after the quote was weighed.
    pub changed: bool,
    pub coded: Vec<Coded>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Story {
    pub finding: Finding,
    pub weighed: Vec<Weighed>,
    /// Quotes under the same codes that nobody has weighed yet.
    pub waiting: Vec<Quote>,
    pub cases_for: Vec<String>,
    pub cases_against: Vec<String>,
    /// Cases without a word for or against.
    pub silent: Vec<String>,
    pub decisions: Vec<Entry>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FindingCard {
    pub finding: Finding,
    pub supports: usize,
    pub against: usize,
    pub aside: usize,
    pub waiting: usize,
    pub changed: usize,
    pub cases_for: usize,
    pub cases_against: usize,
}

/// What one source added to the set of codes in use.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Growth {
    pub source_id: String,
    pub fresh: Vec<String>,
    /// Different codes in use up to and including this source.
    pub known: usize,
    pub codings: usize,
}

/// Two coders often mark the same words with slightly different edges.
fn nearly_same(a: &Selection, b: &Selection) -> bool {
    if a.source_id != b.source_id {
        return false;
    }
    match (a.text(), b.text()) {
        (Some(x), Some(y)) => {
            let shared = x.1.min(y.1).saturating_sub(x.0.max(y.0));
            shared * 10 >= (x.1 - x.0).max(y.1 - y.0) * 7 && shared > 0
        }
        _ => a.id == b.id,
    }
}

impl Ctx<'_> {
    fn rests_on(&self, f: &Finding) -> Vec<String> {
        let mut out = vec![];
        for t in &f.rests {
            if t.kind == "set" {
                out.extend(self.w.sets.iter().filter(|s| s.id == t.id).flat_map(|s| &s.members).filter(|m| m.kind == "code").map(|m| m.id.clone()));
            } else {
                out.push(t.id.clone());
            }
        }
        out
    }

    fn weighed(&self, id: &str) -> Vec<Weighed> {
        let users: HashMap<&str, &str> = self.w.users.iter().map(|u| (u.id.as_str(), u.name.as_str())).collect();
        let mut earlier: HashMap<&str, Vec<&Earlier>> = HashMap::new();
        for e in &self.w.earlier {
            earlier.entry(&e.coding_id).or_default().push(e);
        }
        let at: HashMap<&str, usize> = self.w.sources.iter().enumerate().map(|(i, s)| (s.id.as_str(), i)).collect();
        let places: HashMap<&str, &Selection> = self.w.selections.iter().map(|s| (s.id.as_str(), s)).collect();
        let mut out: Vec<Weighed> = self
            .w
            .evidence
            .iter()
            .filter(|e| e.finding_id == id)
            .filter_map(|e| {
                let quote = self.quote(places.get(e.selection_id.as_str())?, &Filter::default());
                let coded = self
                    .w
                    .codings
                    .iter()
                    .filter(|c| c.selection_id == e.selection_id)
                    .map(|c| Coded {
                        code_id: c.code_id.clone(),
                        by: c.user_id.as_deref().and_then(|u| users.get(u)).copied().unwrap_or_default().into(),
                        at: c.created.clone(),
                        earlier: earlier.get(c.id.as_str()).into_iter().flatten().map(|e| (*e).clone()).collect(),
                    })
                    .collect();
                Some(Weighed { changed: !e.words.is_empty() && e.words != quote.text, evidence: e.clone(), quote, coded })
            })
            .collect();
        out.sort_by_key(|x| (at.get(x.quote.place.source_id.as_str()).copied().unwrap_or(usize::MAX), x.quote.place.page, x.quote.place.start, x.quote.time_ms));
        out
    }

    fn waiting(&self, f: &Finding, weighed: &[Weighed]) -> Vec<Quote> {
        let codes = self.rests_on(f);
        if codes.is_empty() {
            return vec![];
        }
        let mut out: Vec<Quote> = vec![];
        for q in self.retrieve(&Query { any: codes, subcodes: true, ..Default::default() }) {
            if !weighed.iter().any(|x| x.evidence.selection_id == q.selection_id || nearly_same(&x.quote.place, &q.place)) && !out.iter().any(|x| nearly_same(&x.place, &q.place)) {
                out.push(q);
            }
        }
        out
    }

    fn cases_with(&self, weighed: &[Weighed], stance: &str) -> Vec<String> {
        let has: HashSet<&str> = weighed.iter().filter(|x| x.evidence.stance == stance).flat_map(|x| x.quote.cases.iter().map(String::as_str)).collect();
        self.w.cases.iter().filter(|c| has.contains(c.id.as_str())).map(|c| c.id.clone()).collect()
    }

    pub fn finding_cards(&self) -> Vec<FindingCard> {
        self.w
            .findings
            .iter()
            .map(|f| {
                let w = self.weighed(&f.id);
                let n = |s: &str| w.iter().filter(|x| x.evidence.stance == s).count();
                FindingCard {
                    supports: n("for"),
                    against: n("against"),
                    aside: n("aside"),
                    waiting: self.waiting(f, &w).len(),
                    changed: w.iter().filter(|x| x.changed).count(),
                    cases_for: self.cases_with(&w, "for").len(),
                    cases_against: self.cases_with(&w, "against").len(),
                    finding: f.clone(),
                }
            })
            .collect()
    }

    pub fn story(&self, id: &str) -> Option<Story> {
        let finding = self.w.findings.iter().find(|f| f.id == id)?.clone();
        let weighed = self.weighed(id);
        let (cases_for, cases_against) = (self.cases_with(&weighed, "for"), self.cases_with(&weighed, "against"));
        let silent = self.w.cases.iter().filter(|c| !cases_for.contains(&c.id) && !cases_against.contains(&c.id)).map(|c| c.id.clone()).collect();
        let waiting = self.waiting(&finding, &weighed);
        let decisions = self.decisions(&finding, &weighed);
        Some(Story { finding, weighed, waiting, cases_for, cases_against, silent, decisions })
    }

    /// Codes that were merged into these codes belong to their history too.
    pub fn with_merged(&self, codes: impl IntoIterator<Item = String>) -> HashSet<String> {
        let mut all: HashSet<String> = codes.into_iter().collect();
        loop {
            let before = all.len();
            for e in self.w.journal.iter().filter(|e| e.kind == "code" && !e.undone && e.about.len() > 1) {
                if e.about.iter().any(|t| all.contains(t)) {
                    all.extend(e.about.iter().cloned());
                }
            }
            if all.len() == before {
                return all;
            }
        }
    }

    fn decisions(&self, f: &Finding, weighed: &[Weighed]) -> Vec<Entry> {
        let codes = self.with_merged(self.rests_on(f).into_iter().chain(weighed.iter().filter(|x| x.evidence.stance != "aside").flat_map(|x| x.coded.iter().map(|c| c.code_id.clone()))));
        let sets: HashSet<&str> = f.rests.iter().filter(|t| t.kind == "set").map(|t| t.id.as_str()).collect();
        let quotes: HashSet<&str> = weighed.iter().map(|x| x.evidence.selection_id.as_str()).collect();
        self.w
            .journal
            .iter()
            .filter(|e| {
                !e.undone
                    && e.about.iter().any(|t| match e.kind.as_str() {
                        "coding" => quotes.contains(t.as_str()),
                        "theme" => sets.contains(t.as_str()),
                        "finding" => *t == f.id,
                        "code" => codes.contains(t),
                        _ => false,
                    })
            })
            .cloned()
            .collect()
    }

    /// New codes source by source, in the order of the source list.
    pub fn growth(&self) -> Vec<Growth> {
        let place: HashMap<&str, &str> = self.w.selections.iter().map(|s| (s.id.as_str(), s.source_id.as_str())).collect();
        let mut by: HashMap<&str, Vec<&str>> = HashMap::new();
        for c in &self.w.codings {
            if let Some(s) = place.get(c.selection_id.as_str()) {
                by.entry(s).or_default().push(&c.code_id);
            }
        }
        let mut seen: HashSet<&str> = HashSet::new();
        self.w
            .sources
            .iter()
            .filter_map(|s| {
                let list = by.get(s.id.as_str())?;
                let used: HashSet<&str> = list.iter().copied().collect();
                let fresh = self.w.codes.iter().map(|c| c.id.as_str()).filter(|c| used.contains(c) && seen.insert(c)).map(str::to_string).collect();
                Some(Growth { source_id: s.id.clone(), fresh, known: seen.len(), codings: list.len() })
            })
            .collect()
    }
}
