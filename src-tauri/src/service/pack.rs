// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! The evidence pack: one web page that opens without Themeloom and without the internet.
//! It leads from each finding to its quotes, the text around them and the decisions behind
//! the codes. It holds no script and loads nothing.
use super::App;
use super::report::{clock, code_path, place_name, shown, walk};
use crate::core::agreement::AgreementQuery;
use crate::core::analysis::{Ctx, Quote};
use crate::core::model::*;
use crate::core::refi::count;
use crate::core::search::places;
use crate::core::xml::escape;
use crate::error::Result;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PackOptions {
    /// Empty means all findings.
    pub findings: Vec<String>,
    /// The paragraph around each quote.
    pub context: bool,
    pub aside: bool,
    pub codebook: bool,
    pub decisions: bool,
    /// Case names become P1, P2 and coders become Coder A, Coder B.
    pub hide_names: bool,
}

/// Replaces the names of cases and coders wherever they stand as whole words.
pub struct Mask(Vec<(String, String)>);
impl Mask {
    pub fn new(w: &Whole, on: bool) -> Self {
        let mut list: Vec<(String, String)> = vec![];
        if on {
            for (i, c) in w.cases.iter().enumerate() {
                list.push((c.name.trim().into(), format!("P{}", i + 1)));
            }
            for (i, u) in w.users.iter().enumerate() {
                list.push((u.name.trim().into(), format!("Coder {}", char::from(b'A' + (i % 26) as u8))));
            }
            // “Marta” alone means the same person as “Marta Jansen” when nobody else has that name.
            let whole = list.clone();
            for (name, to) in &whole {
                for part in name.split_whitespace().filter(|p| *p != name.as_str() && p.chars().count() > 2 && p.chars().next().is_some_and(char::is_uppercase)) {
                    if whole.iter().filter(|(n, _)| n.split_whitespace().any(|x| x == part)).count() == 1 {
                        list.push((part.into(), to.clone()));
                    }
                }
            }
            list.retain(|x| !x.0.is_empty());
            list.sort_by_key(|x| std::cmp::Reverse(x.0.chars().count()));
        }
        Self(list)
    }
    pub fn of(&self, s: &str) -> String {
        let mut out = s.to_string();
        for (from, to) in &self.0 {
            let hits = places(&out, from, true, true);
            if hits.is_empty() {
                continue;
            }
            let chars: Vec<char> = out.chars().collect();
            let mut next = String::with_capacity(out.len());
            let mut at = 0;
            for (a, b) in hits {
                if a < at {
                    continue;
                }
                next.extend(&chars[at..a]);
                next.push_str(to);
                at = b;
            }
            next.extend(&chars[at..]);
            out = next;
        }
        out
    }
}

/// Facts for the methods section, counted from the project.
pub fn numbers(ctx: &Ctx) -> Vec<(&'static str, String)> {
    let w = ctx.w;
    let mut out = vec![];
    let kinds = [("text", "text", "texts"), ("pdf", "PDF", "PDFs"), ("image", "picture", "pictures"), ("audio", "sound recording", "sound recordings"), ("video", "video", "videos")];
    let list: Vec<String> = kinds.iter().filter_map(|(k, one, many)| Some(count(w.sources.iter().filter(|s| s.kind == *k).count(), one, many)).filter(|s| !s.starts_with("0 "))).collect();
    out.push(("Sources", format!("{} ({})", w.sources.len(), list.join(", "))));
    let words: i64 = ctx.docs.values().map(|d| crate::db::words(&d.text)).sum();
    out.push(("Words read", grouped(words)));
    let ms: i64 = w.sources.iter().filter_map(|s| s.duration_ms).sum();
    if ms > 0 {
        out.push(("Recorded time", clock(ms)));
    }
    out.push(("Cases", w.cases.len().to_string()));
    out.push(("Codes that can be applied", w.codes.iter().filter(|c| c.codable).count().to_string()));
    let coded = w.codings.iter().map(|c| c.selection_id.as_str()).collect::<std::collections::HashSet<_>>().len();
    out.push(("Coded passages", format!("{} with {}", grouped(coded as i64), count(w.codings.len(), "coding", "codings"))));
    let coders: std::collections::HashSet<&str> = w.codings.iter().filter_map(|c| c.user_id.as_deref()).collect();
    out.push(("Coders", coders.len().to_string()));
    let mut days: Vec<&str> = w.codings.iter().filter_map(|c| c.created.get(..10)).collect();
    days.sort_unstable();
    if let (Some(a), Some(b)) = (days.first(), days.last()) {
        out.push(("Coding done", if a == b { day(a) } else { format!("{} to {}", day(a), day(b)) }));
    }
    let growth = ctx.growth();
    if let Some(i) = growth.iter().rposition(|g| !g.fresh.is_empty())
        && growth.len() > 1
    {
        out.push(("Last new code", format!("in coded source {} of {}", i + 1, growth.len())));
    }
    if let Some((a, b, k, n)) = agreement(ctx) {
        out.push(("Coder agreement", format!("Cohen's kappa {k:.2} between {a} and {b}, by character, {}", count(n, "source both coded", "sources both coded"))));
    }
    let made = w.journal.iter().filter(|e| !e.undone && e.kind == "code").count();
    out.push(("Recorded codebook decisions", made.to_string()));
    out
}

/// The two coders with the most shared work.
fn agreement(ctx: &Ctx) -> Option<(String, String, f64, usize)> {
    let mut n: HashMap<&str, usize> = HashMap::new();
    for c in &ctx.w.codings {
        *n.entry(c.user_id.as_deref()?).or_default() += 1;
    }
    let mut users: Vec<&User> = ctx.w.users.iter().filter(|u| n.contains_key(u.id.as_str())).collect();
    users.sort_by_key(|u| std::cmp::Reverse(n.get(u.id.as_str()).copied()));
    let [a, b, ..] = users.as_slice() else { return None };
    let q = AgreementQuery { a: a.id.clone(), b: b.id.clone(), codes: ctx.w.codes.iter().filter(|c| c.codable).map(|c| c.id.clone()).collect(), unit: "character".into(), both_only: true, ..Default::default() };
    let r = ctx.compare(&q);
    Some((a.name.clone(), b.name.clone(), r.pooled.kappa?, r.sources.len() - r.apart.len()))
}

fn grouped(n: i64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn day(iso: &str) -> String {
    iso.get(..10).and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()).map_or_else(|| iso.into(), |d| d.format("%-d %B %Y").to_string())
}

const STYLE: &str = "
:root{color-scheme:light dark;--sheet:#f3f2ec;--panel:#e4e2d8;--ink:#262522;--soft:#56534a;--line:#c3bfb1;--mark:#ddd5b8}
@media(prefers-color-scheme:dark){:root{--sheet:#201f1d;--panel:#2b2926;--ink:#e6e2d6;--soft:#b3aea0;--line:#46433c;--mark:#5a543c}}
*{box-sizing:border-box}body{margin:0;background:var(--sheet);color:var(--ink);font:17px/1.6 Georgia,'Times New Roman',serif}
main{max-width:46rem;margin:0 auto;padding:3rem 1.5rem 6rem}h1{font-size:2rem;line-height:1.2;margin:0 0 .5rem;text-wrap:balance}
h2{font-size:1.5rem;line-height:1.3;margin:4rem 0 .75rem;text-wrap:balance}h3{font-size:1.05rem;margin:2rem 0 .5rem}
p{margin:.5rem 0}.s,dt,summary,nav,th,td,.n{font-family:'Segoe UI',system-ui,sans-serif;font-size:.86rem;line-height:1.5}.s,.n{color:var(--soft)}
a{color:inherit;text-underline-offset:3px}a:focus-visible,summary:focus-visible{outline:2px solid;outline-offset:3px}
nav ol{padding-left:1.4rem}nav li{margin:.35rem 0;font:1rem/1.45 Georgia,serif}dl{display:grid;grid-template-columns:auto 1fr;gap:.35rem 1.5rem;border-block:1px solid var(--line);padding:1rem 0}dt{color:var(--soft)}dd{margin:0;font-family:'Segoe UI',system-ui,sans-serif;font-size:.9rem}
article{border-top:1px solid var(--line);padding:1rem 0;scroll-margin-top:1rem}:target{background:var(--panel);box-shadow:0 0 0 1rem var(--panel)}
blockquote{margin:0;white-space:pre-line}mark{background:var(--mark);color:inherit;padding:.05em 0}.t{display:inline-block;width:.8em;height:.8em;border-radius:2px;margin-right:.35em;vertical-align:-.05em}
details{margin:.5rem 0}summary{cursor:pointer;color:var(--soft)}.box{overflow-x:auto}table{border-collapse:collapse;width:100%}th,td{text-align:left;vertical-align:top;padding:.45rem .75rem .45rem 0;border-bottom:1px solid var(--line)}td:first-child{white-space:nowrap}
del,ins{text-decoration-thickness:1px}@media print{body{background:#fff;color:#000;font-size:11pt}main{max-width:none;padding:0}article{break-inside:avoid}h2,h3{break-after:avoid}}
";

struct Page<'a, 'b> {
    ctx: &'a Ctx<'b>,
    mask: Mask,
    out: String,
}

impl Page<'_, '_> {
    fn e(&self, s: &str) -> String {
        escape(&self.mask.of(s), true)
    }
    fn put(&mut self, s: &str) {
        self.out.push_str(s);
    }

    /// The paragraph with the quote marked in it.
    fn around(&self, q: &Quote) -> Option<String> {
        let (a, b) = q.place.text()?;
        let doc = self.ctx.docs.get(&q.place.source_id)?;
        let before = doc.slice(0, a);
        let after = doc.slice(b, doc.idx.len);
        let left = before.rfind('\n').map_or(before, |i| &before[i + 1..]);
        let right = after.split('\n').next().unwrap_or_default();
        // The question before an answer is part of its sense.
        let asked = before.len().checked_sub(left.len() + 1).map(|i| before[..i].rsplit('\n').next().unwrap_or_default()).filter(|l| !l.trim().is_empty());
        let lead = asked.map(|l| format!("<p class=\"s\">{}</p>", self.e(l))).unwrap_or_default();
        Some(format!("{lead}<p>{}<mark>{}</mark>{}</p>", self.e(left), self.e(doc.slice(a, b)), self.e(right)))
    }

    fn quote(&mut self, id: &str, x: &crate::core::trail::Weighed, o: &PackOptions) {
        let w = self.ctx.w;
        let q = &x.quote;
        self.put(&format!("<article id=\"{id}\"><blockquote>{}</blockquote>", self.e(&shown(q))));
        let mut line = place_name(w, q);
        let cases: Vec<&str> = q.cases.iter().filter_map(|c| w.cases.iter().find(|k| k.id == *c)).map(|c| c.name.as_str()).filter(|n| !line.contains(n)).collect();
        if !cases.is_empty() {
            line = format!("{}. {line}", cases.join(", "));
        }
        self.put(&format!("<p class=\"s\"><a href=\"#{id}\">{id}</a> {}</p>", self.e(&line)));
        if !x.evidence.note.is_empty() {
            self.put(&format!("<p><em>{}</em></p>", self.e(&x.evidence.note)));
        }
        if x.changed {
            self.put(&format!("<p class=\"s\">The text was edited after this quote was weighed. It then read: “{}”</p>", self.e(&x.evidence.words)));
        }
        let mut coded = String::new();
        for c in &x.coded {
            let Some(code) = w.codes.iter().find(|k| k.id == c.code_id) else { continue };
            let was: Vec<String> = c.earlier.iter().map(|e| format!("“{}” until {}", e.was, day(&e.at))).collect();
            coded.push_str(&format!(
                "<p class=\"s\"><span class=\"t\" style=\"background:{}\"></span>{} by {} on {}{}</p>",
                escape(&code.colour, true),
                if o.codebook { format!("<a href=\"#c-{}\">{}</a>", escape(&code.id, true), self.e(&code.name)) } else { self.e(&code.name) },
                self.e(if c.by.is_empty() { "an unknown coder" } else { &c.by }),
                day(&c.at),
                if was.is_empty() { String::new() } else { format!(". It was {}", self.e(&was.join(", then "))) },
            ));
        }
        self.put(&coded);
        if o.context
            && let Some(t) = self.around(q)
        {
            self.put(&format!("<details><summary>In its place in the text</summary>{t}</details>"));
        }
        self.put("</article>");
    }

    fn entries(&mut self, list: &[Entry]) {
        self.put("<div class=\"box\"><table><thead><tr><th>Date</th><th>Decision</th><th>By</th></tr></thead><tbody>");
        for e in list {
            let mut what = self.e(&e.what);
            if !e.was.is_empty() || !e.now.is_empty() {
                what.push_str(&format!("<br><span class=\"s\">Before: {}<br>After: {}</span>", self.e(if e.was.is_empty() { "nothing" } else { &e.was }), self.e(if e.now.is_empty() { "nothing" } else { &e.now })));
            }
            if !e.reason.is_empty() {
                what.push_str(&format!("<br><em>Reason: {}</em>", self.e(&e.reason)));
            }
            self.put(&format!("<tr><td>{}</td><td>{what}</td><td>{}</td></tr>", day(&e.at), self.e(&e.user)));
        }
        self.put("</tbody></table></div>");
    }
}

pub fn html(ctx: &Ctx, o: &PackOptions) -> String {
    let w = ctx.w;
    let mut p = Page { ctx, mask: Mask::new(w, o.hide_names), out: String::with_capacity(1 << 16) };
    let title = p.e(&w.project.name);
    let stories: Vec<_> = w.findings.iter().filter(|f| o.findings.is_empty() || o.findings.contains(&f.id)).filter_map(|f| ctx.story(&f.id)).collect();
    p.put(&format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'\"><meta name=\"referrer\" content=\"no-referrer\"><title>{title}: evidence</title><style>{STYLE}</style></head><body><main><h1>{title}</h1>"
    ));
    if !w.project.description.is_empty() {
        let d = p.e(&w.project.description);
        p.put(&format!("<p>{d}</p>"));
    }
    p.put(&format!("<p class=\"s\">Evidence for {}, written by Themeloom on {}.</p>", count(stories.len(), "finding", "findings"), chrono::Local::now().format("%-d %B %Y")));
    if o.hide_names {
        p.put("<p class=\"s\">Names of cases and coders were replaced. Other details in the quotes were not changed.</p>");
    }
    p.put("<nav aria-label=\"Findings\"><ol>");
    for (i, s) in stories.iter().enumerate() {
        let c = p.e(&s.finding.claim);
        p.put(&format!("<li><a href=\"#F{}\">{c}</a></li>", i + 1));
    }
    p.put("</ol></nav><h2>The study in numbers</h2><dl>");
    for (k, v) in numbers(ctx) {
        let v = p.e(&v);
        p.put(&format!("<dt>{k}</dt><dd>{v}</dd>"));
    }
    p.put("</dl>");
    let name = |ids: &[String]| ids.iter().filter_map(|i| w.cases.iter().find(|c| c.id == *i)).map(|c| c.name.as_str()).collect::<Vec<_>>().join(", ");
    for (i, s) in stories.iter().enumerate() {
        let f = i + 1;
        let claim = p.e(&s.finding.claim);
        p.put(&format!("<section id=\"F{f}\"><h2>{f}. {claim}</h2>"));
        for para in s.finding.reading.split('\n').filter(|l| !l.trim().is_empty()) {
            let t = p.e(para);
            p.put(&format!("<p>{t}</p>"));
        }
        let mut facts = vec![];
        if !s.cases_for.is_empty() {
            facts.push(format!("Supported by {}: {}.", count(s.cases_for.len(), "case", "cases"), name(&s.cases_for)));
        }
        if !s.cases_against.is_empty() {
            facts.push(format!("Spoken against by {}: {}.", count(s.cases_against.len(), "case", "cases"), name(&s.cases_against)));
        }
        if !s.silent.is_empty() {
            facts.push(format!("Nothing weighed from {}: {}.", count(s.silent.len(), "case", "cases"), name(&s.silent)));
        }
        if !s.waiting.is_empty() {
            facts.push(format!("{} under the same codes not weighed yet.", count(s.waiting.len(), "quote", "quotes")));
        }
        let facts = p.e(&facts.join(" "));
        p.put(&format!("<p class=\"s\">{facts}</p>"));
        let mut n = 0;
        for (stance, head) in [("for", "What supports it"), ("against", "What speaks against it"), ("aside", "Looked at and set aside")] {
            let list: Vec<_> = s.weighed.iter().filter(|x| x.evidence.stance == stance).collect();
            if list.is_empty() || (stance == "aside" && !o.aside) {
                continue;
            }
            p.put(&format!("<h3>{head}</h3>"));
            for x in list {
                n += 1;
                p.quote(&format!("F{f}.{n}"), x, o);
            }
        }
        if o.decisions && !s.decisions.is_empty() {
            p.put(&format!("<details><summary>{} behind this finding</summary>", count(s.decisions.len(), "decision", "decisions")));
            p.entries(&s.decisions);
            p.put("</details>");
        }
        p.put("</section>");
    }
    if o.codebook {
        p.put("<h2>Codebook</h2>");
        let mut order = vec![];
        walk(w, None, 0, &mut order);
        for (c, _) in order {
            let path = p.e(&code_path(w, &c.id));
            p.put(&format!("<article id=\"c-{}\"><p><span class=\"t\" style=\"background:{}\"></span><strong>{path}</strong></p>", escape(&c.id, true), escape(&c.colour, true)));
            for (label, t) in [("", &c.definition), ("Use when: ", &c.use_when), ("Do not use when: ", &c.avoid_when)] {
                if !t.is_empty() {
                    let t = p.e(t);
                    p.put(&format!("<p>{label}{t}</p>"));
                }
            }
            p.put("</article>");
        }
    }
    if o.decisions {
        let list: Vec<Entry> = w.journal.iter().filter(|e| !e.undone && matches!(e.kind.as_str(), "code" | "theme" | "finding" | "text" | "source")).cloned().collect();
        if !list.is_empty() {
            p.put("<h2>All decisions</h2><p class=\"s\">Single codings are listed with their quotes. Steps that were undone are left out.</p>");
            p.entries(&list);
        }
    }
    p.put("</main></body></html>\n");
    p.out
}

impl App {
    pub fn save_pack(&self, o: &PackOptions, to: &Path) -> Result<()> {
        let snap = self.with(|s| s.snapshot())?;
        let page = html(&Ctx::new(&snap.whole, &snap.docs), o);
        let part = to.with_extension("html.part");
        std::fs::write(&part, page)?;
        std::fs::rename(&part, to).inspect_err(|_| {
            let _ = std::fs::remove_file(&part);
        })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_hidden_as_whole_words() {
        let mut w = Whole::default();
        for n in ["Marta Jansen", "Ann", "Anna", "Per Jansen"] {
            w.cases.push(Case { id: n.into(), name: n.into(), ..Default::default() });
        }
        w.users.push(User { name: "Ida Brandt".into(), ..Default::default() });
        let m = Mask::new(&w, true);
        assert_eq!(m.of("Marta Jansen, Marta, Anna, Ann and Annabel met Per. Jansen? Ida Brandt"), "P1, P1, P3, P2 and Annabel met P4. Jansen? Coder A");
        assert_eq!(Mask::new(&w, false).of("Marta"), "Marta");
    }

    #[test]
    fn hostile_text_stays_text() {
        let mut w = Whole { project: Project { name: "<script>alert(1)</script>".into(), ..Default::default() }, ..Default::default() };
        w.codes.push(Code { id: "\"><img src=x>".into(), name: "a<b>".into(), colour: "red\" onclick=\"x".into(), ..Default::default() });
        w.findings.push(Finding { id: "f".into(), claim: "<b>bold</b> & more".into(), ..Default::default() });
        let docs = HashMap::new();
        let page = html(&Ctx::new(&w, &docs), &PackOptions { codebook: true, decisions: true, ..Default::default() });
        assert!(!page.contains("<script>") && !page.contains("<img") && !page.contains("onclick=\"x") && page.contains("&lt;b&gt;bold&lt;/b&gt; &amp; more"));
    }
}
