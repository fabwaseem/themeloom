// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! The record of decisions. Every step says in plain words what was decided, so that a
//! reader can follow a finding back to the choices behind it. Steps that decide nothing,
//! such as a new colour or a saved keystroke in a memo, are left out.
use super::ops::Op;
use super::rows::{self, all};
use crate::core::model::*;
use crate::core::refi::count;
use crate::error::Result;
use rusqlite::{Connection, OptionalExtension, params};

/// Writes the entry when the step has changed anything.
pub fn write(db: &Connection, mut e: Entry) -> Result<Option<i64>> {
    let wrote: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM undo_log WHERE grp = (SELECT grp FROM undo_now))", [], |r| r.get(0))?;
    if !wrote {
        return Ok(None);
    }
    e.at = now();
    e.user = coder(db)?;
    e.about.retain(|t| !t.is_empty());
    Ok(Some(rows::insert_entry(db, &e)?))
}

pub fn coder(db: &Connection) -> Result<String> {
    Ok(db.query_row("SELECT u.name FROM users u JOIN project p ON p.user_id = u.id", [], |r| r.get(0)).optional()?.unwrap_or_default())
}

pub fn entry(kind: &str, what: impl Into<String>, about: Vec<String>) -> Entry {
    Entry { kind: kind.into(), what: what.into(), about, ..Default::default() }
}

fn name(db: &Connection, table: &str, id: &str) -> Result<String> {
    Ok(db.query_row(&format!("SELECT name FROM {table} WHERE id = ?"), [id], |r| r.get(0)).optional()?.unwrap_or_default())
}

fn list(names: &[String]) -> String {
    let q: Vec<String> = names.iter().take(6).map(|n| format!("“{n}”")).collect();
    let more = names.len().saturating_sub(6);
    match q.as_slice() {
        [] => String::new(),
        [a] => a.clone(),
        _ if more > 0 => format!("{} and {more} more", q.join(", ")),
        [a @ .., b] => format!("{} and {b}", a.join(", ")),
    }
}

/// The first words of a passage, or what else it is.
pub fn words_of(db: &Connection, s: &Selection) -> Result<String> {
    if let (Some(a), Some(b)) = (s.start, s.end) {
        let (a, b) = (a.min(b), a.max(b));
        let t: Option<String> = db.query_row("SELECT substr(text, ?2 + 1, ?3) FROM source_text WHERE source_id = ?1", params![s.source_id, a, b - a], |r| r.get(0)).optional()?;
        return Ok(t.unwrap_or_default());
    }
    Ok(String::new())
}
fn passage(db: &Connection, s: &Selection) -> Result<String> {
    let s = if s.id.is_empty() { s.clone() } else { rows::one_selection(db, &s.id)? };
    let source = name(db, "sources", &s.source_id)?;
    let words = words_of(db, &s)?;
    if words.is_empty() {
        let what = if s.t1.is_some() { "a stretch of" } else if s.x1.is_some() { "an area of" } else { "all of" };
        return Ok(format!("{what} {source}"));
    }
    let flat = words.split_whitespace().collect::<Vec<_>>().join(" ");
    Ok(format!("“{}” ({source})", shorten(&flat, 70)))
}
/// At most `n` characters, ending at a whole word.
pub fn shorten(s: &str, n: usize) -> String {
    let Some((end, _)) = s.char_indices().nth(n) else { return s.into() };
    let cut = &s[..end];
    let whole = if s[end..].starts_with(' ') { cut } else { cut.rfind(' ').map_or(cut, |i| &cut[..i]) };
    format!("{}…", whole.trim_end_matches([' ', ',', '.', ';', ':']))
}
#[test]
fn shortens_at_a_word() {
    assert_eq!(shorten("six people in", 20), "six people in");
    assert_eq!(shorten("six people in", 12), "six people…");
    assert_eq!(shorten("six, people", 4), "six…");
    assert_eq!(shorten("日本語日本語", 3), "日本語…");
}

fn codings(db: &Connection, ids: &[String]) -> Result<Vec<(String, String, String, String)>> {
    let mut out = vec![];
    for id in ids {
        out.extend(all(
            db,
            "SELECT c.id, c.selection_id, c.code_id, k.name FROM codings c JOIN codes k ON k.id = c.code_id WHERE c.id = ?",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?);
    }
    Ok(out)
}

/// What a step will decide, read before it runs. `None` for steps that decide nothing.
pub fn draft(db: &Connection, op: &Op) -> Result<Option<Entry>> {
    let code = |id: &str| name(db, "codes", id);
    let inside = |id: &Option<String>| -> Result<String> {
        Ok(match id {
            Some(p) => format!(" inside “{}”", code(p)?),
            None => String::new(),
        })
    };
    Ok(Some(match op {
        Op::CreateCode { name, parent_id, .. } => entry("code", format!("Made the code “{}”{}.", name.trim(), inside(parent_id)?), vec![]),
        Op::UpdateCode { code: new } => {
            let Some(old) = rows::codes(db)?.into_iter().find(|c| c.id == new.id) else { return Ok(None) };
            let mut what = vec![];
            let (mut was, mut now) = (vec![], vec![]);
            if old.name != new.name.trim() {
                what.push(format!("Renamed the code “{}” to “{}”.", old.name, new.name.trim()));
            }
            let label = |old: &str, new: &str| if old.is_empty() { "Added" } else if new.is_empty() { "Removed" } else { "Changed" };
            for (field, a, b) in [("definition", &old.definition, &new.definition), ("rule for using", &old.use_when, &new.use_when), ("rule for not using", &old.avoid_when, &new.avoid_when)] {
                if a.trim() != b.trim() {
                    what.push(format!("{} the {field} {}“{}”.", label(a.trim(), b.trim()), if field == "definition" { "of " } else { "" }, new.name.trim()));
                    was.push(a.trim());
                    now.push(b.trim());
                }
            }
            if old.codable != new.codable {
                what.push(format!("“{}” is now {}.", new.name.trim(), if new.codable { "a code that can be applied" } else { "only a heading" }));
            }
            if what.is_empty() {
                return Ok(None);
            }
            Entry { was: was.join("\n"), now: now.join("\n"), ..entry("code", what.join(" "), vec![new.id.clone()]) }
        }
        Op::MoveCode { id, parent_id, .. } => {
            let old: Option<String> = db.query_row("SELECT parent_id FROM codes WHERE id = ?", [id], |r| r.get(0)).optional()?.flatten();
            if old == *parent_id {
                return Ok(None);
            }
            let what = match parent_id {
                Some(p) => format!("Moved the code “{}” into “{}”.", code(id)?, code(p)?),
                None => format!("Moved the code “{}” to the top level.", code(id)?),
            };
            entry("code", what, vec![id.clone()])
        }
        Op::MergeCodes { from, into } => {
            let from: Vec<&String> = from.iter().filter(|f| *f != into).collect();
            let names = from.iter().map(|f| code(f)).collect::<Result<Vec<_>>>()?;
            let mut n = 0i64;
            for f in &from {
                n += db.query_row("SELECT COUNT(*) FROM codings WHERE code_id = ?", [f], |r| r.get::<_, i64>(0))?;
            }
            let mut about: Vec<String> = from.into_iter().cloned().collect();
            about.push(into.clone());
            entry("code", format!("Merged {} into “{}”. {} moved.", list(&names), code(into)?, count(n as usize, "quote", "quotes")), about)
        }
        Op::SplitCode { id, name, coding_ids, keep, .. } => entry(
            "code",
            format!("Split the code “{}”: {} {} “{}”.", code(id)?, count(coding_ids.len(), "quote", "quotes"), if *keep { "also got" } else { "moved to" }, name.trim()),
            vec![id.clone()],
        ),
        Op::DeleteCodes { ids } => {
            let names = ids.iter().map(|f| code(f)).collect::<Result<Vec<_>>>()?;
            let mut n = 0i64;
            for id in ids {
                n += db.query_row("WITH RECURSIVE t(id) AS (SELECT ?1 UNION SELECT c.id FROM codes c JOIN t ON c.parent_id = t.id) SELECT COUNT(*) FROM codings WHERE code_id IN (SELECT id FROM t)", [id], |r| r.get::<_, i64>(0))?;
            }
            entry("code", format!("Removed the {} {} with {}.", if ids.len() == 1 { "code" } else { "codes" }, list(&names), count(n as usize, "coding", "codings")), ids.clone())
        }

        Op::AddCodings { place, code_ids, new_code, .. } => {
            let mut names = code_ids.iter().map(|c| code(c)).collect::<Result<Vec<_>>>()?;
            names.extend(new_code.iter().map(|n| n.trim().to_string()));
            entry("coding", format!("Coded {} as {}.", passage(db, place)?, list(&names)), code_ids.clone())
        }
        Op::RemoveCodings { ids } => {
            let c = codings(db, ids)?;
            let mut names: Vec<String> = c.iter().map(|x| x.3.clone()).collect();
            names.sort();
            names.dedup();
            let from = match c.as_slice() {
                [] => return Ok(None),
                [one, rest @ ..] if rest.iter().all(|r| r.1 == one.1) => passage(db, &rows::one_selection(db, &one.1)?)?,
                all => count(all.len(), "passage", "passages"),
            };
            entry("coding", format!("Took {} off {from}.", list(&names)), c.iter().flat_map(|x| [x.1.clone(), x.2.clone()]).collect())
        }
        Op::Recode { ids, code_id } => {
            let c = codings(db, ids)?;
            let mut names: Vec<String> = c.iter().map(|x| x.3.clone()).collect();
            names.sort();
            names.dedup();
            let mut about: Vec<String> = c.iter().flat_map(|x| [x.1.clone(), x.2.clone()]).collect();
            about.push(code_id.clone());
            entry("coding", format!("Changed {} from {} to “{}”.", count(c.len(), "coding", "codings"), list(&names), code(code_id)?), about)
        }
        Op::ResizeSelection { place } => entry("coding", format!("Changed where a passage begins or ends: {}.", passage(db, &rows::one_selection(db, &place.id)?)?), vec![place.id.clone()]),

        Op::EditText { source_id, .. } => entry("text", format!("Edited the text of {}.", name(db, "sources", source_id)?), vec![source_id.clone()]),
        // The names themselves stay out of the record: hiding them was the point.
        Op::ReplaceNames { swaps, source_ids, .. } => entry("text", format!("Replaced {} in {}.", count(swaps.len(), "name", "names"), count(source_ids.len(), "text", "texts")), source_ids.clone()),
        Op::UpdateSource { id, name: new, .. } => {
            let old = name(db, "sources", id)?;
            if old == new.trim() {
                return Ok(None);
            }
            entry("source", format!("Renamed the source “{old}” to “{}”.", new.trim()), vec![id.clone()])
        }
        Op::DeleteSources { ids } => {
            let names = ids.iter().map(|f| name(db, "sources", f)).collect::<Result<Vec<_>>>()?;
            entry("source", format!("Removed the {} {}.", if ids.len() == 1 { "source" } else { "sources" }, list(&names)), ids.clone())
        }
        Op::AssignSpeakers { source_id, speakers } => entry("case", format!("Linked {} in {} to cases.", count(speakers.len(), "speaker", "speakers"), name(db, "sources", source_id)?), vec![source_id.clone()]),
        Op::DeleteCases { ids } => {
            let names = ids.iter().map(|f| name(db, "cases", f)).collect::<Result<Vec<_>>>()?;
            entry("case", format!("Removed the {} {}.", if ids.len() == 1 { "case" } else { "cases" }, list(&names)), ids.clone())
        }
        Op::SaveCase { case } if case.id.is_empty() => entry("case", format!("Added the case “{}”.", case.name.trim()), vec![]),
        Op::SetValue { value } => {
            let old: Option<String> = db.query_row("SELECT value FROM attribute_values WHERE attribute_id = ? AND target_id = ?", params![value.attribute_id, value.target_id], |r| r.get(0)).optional()?;
            let who = [name(db, "cases", &value.target_id)?, name(db, "sources", &value.target_id)?].concat();
            Entry { was: old.unwrap_or_default(), now: value.value.clone(), ..entry("case", format!("Changed {} of {who}.", name(db, "attributes", &value.attribute_id)?), vec![value.target_id.clone()]) }
        }

        Op::SaveSet { set } => {
            let what = if set.kind == "theme" { "theme" } else { "group" };
            if set.id.is_empty() {
                entry("theme", format!("Made the {what} “{}”.", set.name.trim()), vec![])
            } else {
                let Some(old) = rows::sets(db)?.into_iter().find(|s| s.id == set.id) else { return Ok(None) };
                if old.name != set.name.trim() {
                    entry("theme", format!("Renamed the {what} “{}” to “{}”.", old.name, set.name.trim()), vec![set.id.clone()])
                } else if old.description.trim() != set.description.trim() {
                    Entry { was: old.description, now: set.description.clone(), ..entry("theme", format!("Changed the description of the {what} “{}”.", old.name), vec![set.id.clone()]) }
                } else if old.members.len() != set.members.len() {
                    entry("theme", format!("Changed what belongs to the {what} “{}”.", old.name), vec![set.id.clone()])
                } else {
                    return Ok(None);
                }
            }
        }
        Op::DeleteSets { ids } => {
            let names = ids.iter().map(|f| name(db, "sets", f)).collect::<Result<Vec<_>>>()?;
            entry("theme", format!("Took apart {}.", list(&names)), ids.clone())
        }
        Op::SetMember { set_id, member, on } => {
            let item = if member.kind == "code" { code(&member.id)? } else { name(db, "sources", &member.id)? };
            entry("theme", format!("{} “{item}” {} “{}”.", if *on { "Put" } else { "Took" }, if *on { "into" } else { "out of" }, name(db, "sets", set_id)?), vec![set_id.clone(), member.id.clone()])
        }
        Op::SaveMemo { memo, .. } if memo.id.is_empty() => entry("memo", "Began a memo.", memo.links.iter().map(|l| l.id.clone()).collect()),
        Op::DeleteMemos { ids } => entry("memo", format!("Removed {}.", count(ids.len(), "memo", "memos")), ids.clone()),

        Op::SaveFinding { finding } => match rows::findings(db)?.into_iter().find(|f| f.id == finding.id) {
            None => entry("finding", format!("Wrote the finding “{}”.", finding.claim.trim()), vec![]),
            Some(old) if old.claim != finding.claim.trim() => Entry { was: old.claim, now: finding.claim.trim().into(), ..entry("finding", "Changed the wording of a finding.", vec![old.id]) },
            Some(old) if old.rests != finding.rests => {
                let mut names = vec![];
                for t in &finding.rests {
                    names.push(name(db, if t.kind == "set" { "sets" } else { "codes" }, &t.id)?);
                }
                let on = if names.is_empty() { "nothing yet".into() } else { list(&names) };
                entry("finding", format!("The finding “{}” now rests on {on}.", old.claim), vec![old.id])
            }
            Some(_) => return Ok(None),
        },
        Op::DeleteFindings { ids } => {
            let names: Vec<String> = rows::findings(db)?.into_iter().filter(|f| ids.contains(&f.id)).map(|f| f.claim).collect();
            entry("finding", format!("Removed the {} {}.", if ids.len() == 1 { "finding" } else { "findings" }, list(&names)), ids.clone())
        }
        Op::Weigh { finding_id, places, stance } => {
            let claim: String = db.query_row("SELECT claim FROM findings WHERE id = ?", [finding_id], |r| r.get(0)).optional()?.unwrap_or_default();
            let what = match places.as_slice() {
                [one] => passage(db, one)?,
                all => count(all.len(), "passage", "passages"),
            };
            let how = match stance.as_deref() {
                Some("for") => "supports",
                Some("against") => "speaks against",
                Some(_) => "says nothing about",
                None => "is no longer weighed for",
            };
            let mut about = vec![finding_id.clone()];
            about.extend(places.iter().map(|p| p.id.clone()));
            entry("finding", format!("Decided that {what} {how} “{claim}”."), about)
        }
        _ => return Ok(None),
    }))
}
