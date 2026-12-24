// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! What the user sees in tables and lists, as documents.
use super::App;
use super::pack::day;
use crate::core::agreement::{Agreement, AgreementQuery};
use crate::core::analysis::{Ctx, Filter, MatrixQuery, Query, Quote, WordQuery};
use crate::core::draft::{Check, Checked};
use crate::core::docx_out::{Block, Cell, Report, Table};
use crate::core::model::*;
use crate::core::refi::count;
use crate::core::search::FindQuery;
use crate::error::Result;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Wanted {
    Codebook,
    Quotes { query: Query },
    Matrix { query: MatrixQuery },
    Together { codes: Vec<String>, subcodes: bool, filter: Filter },
    Words { query: WordQuery },
    Find { query: FindQuery },
    Agreement { query: AgreementQuery },
    Memos,
    Cases,
    /// Findings with their quotes.
    Findings,
    Decisions,
    Growth,
    /// The last manuscript that was checked.
    Draft,
}

/// `12:05` or `1:02:05`.
pub fn clock(ms: i64) -> String {
    let s = ms / 1000;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

struct Names<'a> {
    codes: HashMap<&'a str, &'a Code>,
    sources: HashMap<&'a str, &'a str>,
    cases: HashMap<&'a str, &'a str>,
    users: HashMap<&'a str, &'a str>,
}

impl<'a> Names<'a> {
    fn new(w: &'a Whole) -> Self {
        Self {
            codes: w.codes.iter().map(|c| (c.id.as_str(), c)).collect(),
            sources: w.sources.iter().map(|c| (c.id.as_str(), c.name.as_str())).collect(),
            cases: w.cases.iter().map(|c| (c.id.as_str(), c.name.as_str())).collect(),
            users: w.users.iter().map(|c| (c.id.as_str(), c.name.as_str())).collect(),
        }
    }
    /// `Parent › Child`, because the same short name can occur twice.
    fn code(&self, id: &str) -> String {
        let mut parts = vec![];
        let mut at = Some(id);
        while let Some(c) = at.and_then(|i| self.codes.get(i)) {
            parts.push(c.name.as_str());
            at = c.parent_id.as_deref();
            if parts.len() > 20 {
                break;
            }
        }
        parts.reverse();
        parts.join(" › ")
    }
    fn place(&self, q: &Quote) -> String {
        let mut s = self.sources.get(q.place.source_id.as_str()).copied().unwrap_or_default().to_string();
        if let Some(p) = q.place.page {
            s.push_str(&format!(", page {p}"));
        } else if let Some(t) = q.time_ms {
            s.push_str(&format!(", {}", clock(t)));
        } else if let Some(l) = q.line {
            s.push_str(&format!(", paragraph {l}"));
        } else if q.place.is_whole() {
            s.push_str(", whole source");
        }
        s
    }
}

pub fn code_path(w: &Whole, id: &str) -> String {
    Names::new(w).code(id)
}
pub fn place_name(w: &Whole, q: &Quote) -> String {
    Names::new(w).place(q)
}

pub fn shown(q: &Quote) -> String {
    if !q.text.is_empty() {
        return q.text.clone();
    }
    match (q.place.region(), q.place.time()) {
        (Some((_, x, y, x2, y2)), _) => format!("[Picture area {x:.0}, {y:.0} to {x2:.0}, {y2:.0}]"),
        (_, Some((a, b))) => format!("[Recording {} to {}]", clock(a), clock(b)),
        _ => "[Whole source]".into(),
    }
}

fn filter_note(w: &Whole, f: &Filter) -> Option<String> {
    let n = Names::new(w);
    let list = |ids: &[String], names: &HashMap<&str, &str>| ids.iter().filter_map(|i| names.get(i.as_str()).copied()).collect::<Vec<_>>().join(", ");
    let mut parts = vec![];
    if !f.sources.is_empty() {
        parts.push(format!("sources: {}", list(&f.sources, &n.sources)));
    }
    if !f.groups.is_empty() {
        let sets: HashMap<&str, &str> = w.sets.iter().map(|s| (s.id.as_str(), s.name.as_str())).collect();
        parts.push(format!("groups: {}", list(&f.groups, &sets)));
    }
    if !f.cases.is_empty() {
        parts.push(format!("cases: {}", list(&f.cases, &n.cases)));
    }
    if !f.users.is_empty() {
        parts.push(format!("coders: {}", list(&f.users, &n.users)));
    }
    for t in &f.attributes {
        let name = w.attributes.iter().find(|a| a.id == t.attribute).map_or("", |a| a.name.as_str());
        let op = match t.op.as_str() {
            "isNot" => "is not",
            "atLeast" => "is at least",
            "atMost" => "is at most",
            "contains" => "contains",
            "empty" => "is empty",
            _ => "is",
        };
        parts.push(format!("{name} {op} {}", t.value).trim().to_string());
    }
    (!parts.is_empty()).then(|| format!("Limited to {}.", parts.join("; ")))
}

fn table(name: &str, head: &[&str], rows: Vec<Vec<Cell>>) -> Block {
    Block::Table(Table { name: name.into(), head: head.iter().map(|s| s.to_string()).collect(), rows })
}
fn num(v: f64) -> Cell {
    Cell::Number((v * 1000.0).round() / 1000.0)
}
fn plain_table(name: &str, head: Vec<String>, rows: Vec<Vec<Cell>>) -> Block {
    Block::Table(Table { name: name.into(), head, rows })
}

pub fn build(ctx: &Ctx, wanted: &Wanted, draft: Option<&Checked>, sheet: bool) -> Report {
    let w = ctx.w;
    let n = Names::new(w);
    let today = chrono::Local::now().format("%-d %B %Y");
    let mut r = Report { subtitle: format!("{} · {today}", w.project.name), ..Default::default() };
    match wanted {
        Wanted::Codebook => {
            r.title = "Codebook".into();
            let counts = ctx.theme_counts(&Filter::default());
            let mut order: Vec<(&Code, usize)> = vec![];
            walk(w, None, 0, &mut order);
            if sheet {
                let rows = order
                    .iter()
                    .map(|(c, depth)| {
                        let example = first_example(ctx, &c.id).map_or(Cell::Empty, |q| shown(&q).into());
                        vec![n.code(&c.id).into(), Cell::Number(*depth as f64 + 1.0), c.definition.as_str().into(), c.use_when.as_str().into(), c.avoid_when.as_str().into(), counts.get(&c.id).copied().unwrap_or(0).into(), example, c.colour.as_str().into()]
                    })
                    .collect();
                r.blocks.push(table("Codebook", &["Code", "Level", "Definition", "Use when", "Do not use when", "Quotes", "Example", "Colour"], rows));
            } else {
                for (c, depth) in order {
                    r.blocks.push(Block::Heading((depth + 1).min(4) as u8, c.name.clone()));
                    let used = counts.get(&c.id).copied().unwrap_or(0);
                    r.blocks.push(Block::Note(if c.codable { count(used as usize, "quote", "quotes") } else { "Heading only".into() }));
                    if !c.definition.is_empty() {
                        r.blocks.push(Block::Para(c.definition.clone()));
                    }
                    if !c.use_when.is_empty() {
                        r.blocks.push(Block::Para(format!("Use when: {}", c.use_when)));
                    }
                    if !c.avoid_when.is_empty() {
                        r.blocks.push(Block::Para(format!("Do not use when: {}", c.avoid_when)));
                    }
                    if let Some(q) = first_example(ctx, &c.id) {
                        r.blocks.push(Block::Quote { text: shown(&q), from: n.place(&q), colour: c.colour.clone() });
                    }
                }
            }
        }
        Wanted::Quotes { query } => {
            r.title = "Quotes".into();
            let found = ctx.retrieve(query);
            r.blocks.extend(filter_note(w, &query.filter).map(Block::Note));
            let comment = |q: &Quote| q.place.comment.clone();
            if sheet {
                let rows = found
                    .iter()
                    .map(|q| {
                        let mut codes: Vec<String> = q.codes.iter().map(|c| n.code(&c.code_id)).collect();
                        codes.sort();
                        codes.dedup();
                        let mut coders: Vec<&str> = q.codes.iter().filter_map(|c| n.users.get(c.user_id.as_deref()?).copied()).collect();
                        coders.sort_unstable();
                        coders.dedup();
                        vec![
                            shown(q).into(),
                            codes.join("; ").into(),
                            n.sources.get(q.place.source_id.as_str()).copied().unwrap_or_default().into(),
                            n.place(q).into(),
                            q.cases.iter().filter_map(|c| n.cases.get(c.as_str()).copied()).collect::<Vec<_>>().join("; ").into(),
                            coders.join("; ").into(),
                            comment(q).into(),
                        ]
                    })
                    .collect();
                r.blocks.push(table("Quotes", &["Quote", "Codes", "Source", "Place", "Cases", "Coders", "Comment"], rows));
            } else {
                // Under the codes that were asked for, or under every code found.
                let asked = ctx.expand(&query.any, query.subcodes);
                let mut order: Vec<(&Code, usize)> = vec![];
                walk(w, None, 0, &mut order);
                r.blocks.push(Block::Note(count(found.len(), "quote", "quotes")));
                for (c, _) in order.iter().filter(|(c, _)| query.any.is_empty() || asked.contains(c.id.as_str())) {
                    let list: Vec<&Quote> = found.iter().filter(|q| q.codes.iter().any(|x| x.code_id == c.id)).collect();
                    if list.is_empty() {
                        continue;
                    }
                    r.blocks.push(Block::Heading(1, n.code(&c.id)));
                    for q in list {
                        r.blocks.push(Block::Quote { text: shown(q), from: n.place(q), colour: c.colour.clone() });
                        if !q.place.comment.is_empty() {
                            r.blocks.push(Block::Note(format!("Comment: {}", comment(q))));
                        }
                    }
                }
            }
        }
        Wanted::Matrix { query } => {
            r.title = "Codes across the project".into();
            r.blocks.extend(filter_note(w, &query.filter).map(Block::Note));
            let what = match query.measure.as_str() {
                "words" => "Words in quotes",
                "sources" => "Sources with the code",
                _ => "Quotes",
            };
            r.blocks.push(Block::Note(format!("Numbers show: {}. A quote that belongs to several columns counts in each, and once in the total.", what.to_lowercase())));
            let m = ctx.matrix(query);
            let mut head = vec!["Code".to_string()];
            head.extend(m.columns.iter().map(|c| c.name.clone()));
            head.push("Total".into());
            let rows = m
                .rows
                .iter()
                .map(|row| std::iter::once(n.code(&row.code_id).into()).chain(row.cells.iter().map(|c| Cell::from(*c))).chain(std::iter::once(row.total.into())).collect())
                .collect();
            r.blocks.push(plain_table(what, head, rows));
        }
        Wanted::Together { codes, subcodes, filter } => {
            r.title = "Codes that occur together".into();
            r.blocks.extend(filter_note(w, filter).map(Block::Note));
            let t = ctx.together(codes, *subcodes, filter);
            let head = || std::iter::once("Code".to_string()).chain(codes.iter().map(|c| n.code(c))).collect::<Vec<_>>();
            r.blocks.push(Block::Para("How many passages carry both codes. The diagonal shows the quotes of each code.".into()));
            r.blocks.push(plain_table("Passages", head(), codes.iter().enumerate().map(|(i, c)| std::iter::once(n.code(c).into()).chain(t.counts[i].iter().map(|v| Cell::from(*v))).collect()).collect()));
            r.blocks.push(Block::Para("Overlap: text under both codes divided by text under either code.".into()));
            r.blocks.push(plain_table(
                "Overlap",
                head(),
                codes.iter().enumerate().map(|(i, c)| std::iter::once(n.code(c).into()).chain(t.share[i].iter().enumerate().map(|(j, v)| if i == j { Cell::Empty } else { Cell::Percent(*v) })).collect()).collect(),
            ));
        }
        Wanted::Words { query } => {
            r.title = "Word frequency".into();
            r.blocks.extend(filter_note(w, &query.filter).map(Block::Note));
            let x = ctx.words(query);
            r.blocks.push(Block::Note(format!("{} in all, {} different after leaving out common words.", count(x.total as usize, "word", "words"), x.different)));
            let rows = x.rows.iter().map(|v| vec![v.word.as_str().into(), v.count.into(), v.sources.into(), if x.total == 0 { Cell::Empty } else { Cell::Percent(v.count as f64 / x.total as f64) }]).collect();
            r.blocks.push(table("Words", &["Word", "Count", "Sources", "Share of all words"], rows));
        }
        Wanted::Find { query } => {
            r.title = format!("“{}” in context", query.term.trim());
            r.blocks.extend(filter_note(w, &query.filter).map(Block::Note));
            let f = ctx.find(query);
            r.blocks.push(Block::Note(count(f.total, "place", "places")));
            let rows = f.hits.iter().map(|h| vec![n.sources.get(h.source_id.as_str()).copied().unwrap_or_default().into(), Cell::Number(h.line as f64), h.left.as_str().into(), h.hit.as_str().into(), h.right.as_str().into()]).collect();
            r.blocks.push(table("In context", &["Source", "Paragraph", "Before", "Match", "After"], rows));
        }
        Wanted::Agreement { query } => {
            r.title = "Coder agreement".into();
            let name = |id: &str| n.users.get(id).copied().unwrap_or("?").to_string();
            let c = ctx.compare(query);
            let unit = match query.unit.as_str() {
                "sentence" => "sentence",
                "line" => "paragraph",
                _ => "character",
            };
            r.blocks.push(Block::Para(format!("{} compared with {}. Each {unit} of text is one decision: coded or not coded.", name(&query.a), name(&query.b))));
            r.blocks.push(Block::Para("Observed agreement (Po) = (both + neither) / all. Chance agreement (Pe) = share coded by one × share coded by the other + share left by one × share left by the other. Cohen's kappa = (Po − Pe) / (1 − Pe).".into()));
            let line = |label: String, a: &Agreement| {
                let k = a.counts;
                vec![label.into(), k.both.into(), k.only_a.into(), k.only_b.into(), k.neither.into(), Cell::Percent(a.observed), Cell::Percent(a.chance), a.kappa.map_or(Cell::Text("not defined".into()), num)]
            };
            let mut rows = vec![];
            for row in &c.rows {
                rows.push(line(n.code(&row.code_id), &row.all));
                for s in &row.sources {
                    rows.push(line(format!("    {}", n.sources.get(s.source_id.as_str()).copied().unwrap_or_default()), &s.result));
                }
            }
            rows.push(line("All codes together".into(), &c.pooled));
            if !c.apart.is_empty() {
                let list: Vec<_> = c.apart.iter().filter_map(|s| n.sources.get(s.as_str()).copied()).collect();
                r.blocks.push(Block::Para(format!("Without text, so shown by themselves and not part of the totals: {}.", list.join(", "))));
            }
            let (a, b) = (name(&query.a), name(&query.b));
            r.blocks.push(plain_table("Agreement", vec!["Code".into(), "Both".into(), format!("Only {a}"), format!("Only {b}"), "Neither".into(), "Agreement".into(), "By chance".into(), "Kappa".into()], rows));
            if let Some(k) = c.mean_kappa {
                r.blocks.push(Block::Para(format!("Mean kappa over the codes: {k:.3}.")));
            }
        }
        Wanted::Memos => {
            r.title = "Memos".into();
            if sheet {
                let rows = w.memos.iter().map(|m| vec![m.title.as_str().into(), m.body.as_str().into(), about(ctx, &n, m).join("; ").into(), m.created.as_str().into(), m.modified.as_str().into()]).collect();
                r.blocks.push(table("Memos", &["Title", "Text", "About", "Created", "Changed"], rows));
            } else {
                for m in &w.memos {
                    r.blocks.push(Block::Heading(1, m.title.clone()));
                    let links = about(ctx, &n, m);
                    if !links.is_empty() {
                        r.blocks.push(Block::Note(format!("About: {}", links.join("; "))));
                    }
                    r.blocks.extend(m.body.split('\n').filter(|l| !l.trim().is_empty()).map(|l| Block::Para(l.into())));
                }
            }
        }
        Wanted::Cases => {
            r.title = "Cases".into();
            let mut head = vec!["Case".to_string(), "Description".into()];
            head.extend(w.attributes.iter().map(|a| a.name.clone()));
            head.push("Sources".into());
            let rows = w
                .cases
                .iter()
                .map(|c| {
                    let mut row: Vec<Cell> = vec![c.name.as_str().into(), c.description.as_str().into()];
                    for a in &w.attributes {
                        let v = w.values.iter().find(|v| v.attribute_id == a.id && v.target_id == c.id).map_or("", |v| v.value.as_str());
                        row.push(match (a.kind.as_str(), v.parse::<f64>()) {
                            ("Integer" | "Float", Ok(x)) => Cell::Number(x),
                            ("Boolean", _) => match v { "true" => "Yes".into(), "false" => "No".into(), _ => Cell::Empty },
                            _ if v.is_empty() => Cell::Empty,
                            _ => v.into(),
                        });
                    }
                    let mut src: Vec<&str> = w.case_links.iter().filter(|l| l.case_id == c.id).filter_map(|l| n.sources.get(l.source_id.as_str()).copied()).collect();
                    src.sort_unstable();
                    src.dedup();
                    row.push(src.join("; ").into());
                    row
                })
                .collect();
            r.blocks.push(plain_table("Cases", head, rows));
        }
        Wanted::Findings => {
            r.title = "Findings and their evidence".into();
            let word = |s: &str| match s { "for" => "Supports", "against" => "Speaks against", _ => "Set aside" };
            let names = |ids: &[String]| ids.iter().filter_map(|c| n.cases.get(c.as_str()).copied()).collect::<Vec<_>>().join(", ");
            let mut rows = vec![];
            for (i, f) in w.findings.iter().enumerate() {
                let Some(s) = ctx.story(&f.id) else { continue };
                r.blocks.push(Block::Heading(1, format!("{}. {}", i + 1, f.claim)));
                r.blocks.extend(f.reading.split('\n').filter(|l| !l.trim().is_empty()).map(|l| Block::Para(l.into())));
                r.blocks.push(Block::Note(format!(
                    "Supported by {}. Spoken against by {}. {} under the same codes not weighed yet.",
                    count(s.cases_for.len(), "case", "cases"),
                    count(s.cases_against.len(), "case", "cases"),
                    count(s.waiting.len(), "quote", "quotes")
                )));
                for stance in ["for", "against", "aside"] {
                    let list: Vec<_> = s.weighed.iter().filter(|x| x.evidence.stance == stance).collect();
                    if list.is_empty() {
                        continue;
                    }
                    r.blocks.push(Block::Heading(2, word(stance).into()));
                    for x in list {
                        let codes: Vec<String> = x.coded.iter().map(|c| n.code(&c.code_id)).collect();
                        let colour = x.coded.first().and_then(|c| n.codes.get(c.code_id.as_str())).map_or("#5a5c63".into(), |c| c.colour.clone());
                        r.blocks.push(Block::Quote { text: shown(&x.quote), from: n.place(&x.quote), colour });
                        if !x.evidence.note.is_empty() {
                            r.blocks.push(Block::Note(x.evidence.note.clone()));
                        }
                        rows.push(vec![Cell::Number(i as f64 + 1.0), f.claim.as_str().into(), word(stance).into(), shown(&x.quote).into(), n.place(&x.quote).into(), names(&x.quote.cases).into(), codes.join("; ").into(), x.evidence.note.as_str().into()]);
                    }
                }
            }
            if sheet {
                r.blocks = vec![table("Evidence", &["Number", "Finding", "Weight", "Quote", "Place", "Cases", "Codes", "Note"], rows)];
            }
        }
        Wanted::Decisions => {
            r.title = "Record of decisions".into();
            r.blocks.push(Block::Note("Steps that were undone are left out. Decisions made before this record began are not in it.".into()));
            let rows = w.journal.iter().filter(|e| !e.undone).map(|e| vec![day(&e.at).into(), e.user.as_str().into(), e.what.as_str().into(), e.was.as_str().into(), e.now.as_str().into(), e.reason.as_str().into()]).collect();
            r.blocks.push(table("Decisions", &["Date", "By", "Decision", "Before", "After", "Reason"], rows));
        }
        Wanted::Growth => {
            r.title = "New codes in each source".into();
            r.blocks.push(Block::Note("Sources in the order of the source list. A code is new in the first source where it is used.".into()));
            let rows = ctx
                .growth()
                .iter()
                .map(|g| {
                    let fresh: Vec<String> = g.fresh.iter().map(|c| n.code(c)).collect();
                    vec![n.sources.get(g.source_id.as_str()).copied().unwrap_or_default().into(), Cell::Number(g.codings as f64), Cell::Number(fresh.len() as f64), Cell::Number(g.known as f64), fresh.join("; ").into()]
                })
                .collect();
            r.blocks.push(table("New codes", &["Source", "Codings", "New codes", "Codes so far", "Which"], rows));
        }
        Wanted::Draft => {
            r.title = "Quotations checked".into();
            let Some(d) = draft else { return r };
            r.subtitle = format!("{} · {}", d.name, r.subtitle);
            let quotes: Vec<&Check> = d.checks.iter().filter(|c| c.verdict != "term").collect();
            let ok = quotes.iter().filter(|c| c.verdict == "exact" && c.flags.is_empty()).count();
            r.blocks.push(Block::Para(format!("{} checked. {ok} match the texts word for word and need nothing. Letter case and punctuation were not compared.", count(quotes.len(), "quotation", "quotations"))));
            let rows = quotes
                .iter()
                .map(|c| {
                    let place = c.places.first().map(|p| {
                        let q = ctx.quote(p, &Filter::default());
                        n.place(&q)
                    });
                    vec![c.text.as_str().into(), verdict(c).into(), crate::core::draft::right_words(ctx, &c.places).into(), place.unwrap_or_default().into(), c.cases.iter().filter_map(|x| n.cases.get(x.as_str()).copied()).collect::<Vec<_>>().join("; ").into()]
                })
                .collect();
            r.blocks.push(table("Quotations", &["In the manuscript", "Result", "In the texts", "Place", "Cases"], rows));
        }
    }
    r
}

/// The result of a check in words.
fn verdict(c: &Check) -> String {
    let mut out = vec![match c.verdict {
        "exact" => "Word for word".to_string(),
        "changed" => format!("{} differ", count(c.off, "word", "words")),
        _ => "Not found in any text".into(),
    }];
    for f in &c.flags {
        out.push(
            match *f {
                "meaning" => "a word that can turn the meaning differs",
                "person" => "another person said this",
                "interviewer" => "the interviewer said this",
                "order" => "the parts stand in another order",
                "spliced" => "the parts come from different texts",
                _ => continue,
            }
            .into(),
        );
    }
    out.join("; ")
}

/// Codes in the order of the codebook with their depth.
pub fn walk<'a>(w: &'a Whole, parent: Option<&str>, depth: usize, out: &mut Vec<(&'a Code, usize)>) {
    if depth > 40 {
        return;
    }
    for c in w.codes.iter().filter(|c| c.parent_id.as_deref() == parent) {
        out.push((c, depth));
        walk(w, Some(&c.id), depth + 1, out);
    }
}

fn first_example(ctx: &Ctx, code: &str) -> Option<Quote> {
    let c = ctx.w.codings.iter().find(|c| c.example && c.code_id == code)?;
    let s = ctx.w.selections.iter().find(|s| s.id == c.selection_id)?;
    Some(ctx.quote(s, &Filter::default()))
}

fn about(ctx: &Ctx, n: &Names, m: &Memo) -> Vec<String> {
    let passage = |id: &str| {
        let s = ctx.w.selections.iter().find(|s| s.id == id)?;
        let q = ctx.quote(s, &Filter::default());
        let text: String = shown(&q).chars().take(80).collect();
        Some(format!("“{text}” ({})", n.place(&q)))
    };
    m.links
        .iter()
        .filter_map(|l| match l.kind.as_str() {
            "code" => Some(format!("code {}", n.code(&l.id))),
            "source" => n.sources.get(l.id.as_str()).map(|s| format!("source {s}")),
            "case" => n.cases.get(l.id.as_str()).map(|s| format!("case {s}")),
            "set" => ctx.w.sets.iter().find(|s| s.id == l.id).map(|s| format!("theme {}", s.name)),
            "selection" => passage(&l.id),
            "coding" => passage(&ctx.w.codings.iter().find(|c| c.id == l.id)?.selection_id),
            "project" => Some("the project".into()),
            _ => None,
        })
        .collect()
}

impl App {
    pub fn save_report(&self, wanted: &Wanted, to: &Path) -> Result<()> {
        let snap = self.with(|s| s.snapshot())?;
        let ctx = Ctx::new(&snap.whole, &snap.docs);
        let sheet = !to.extension().is_some_and(|e| e.eq_ignore_ascii_case("docx"));
        build(&ctx, wanted, self.last_draft().as_deref(), sheet).save(to)
    }
}
