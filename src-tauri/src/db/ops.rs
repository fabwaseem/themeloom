// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Every change a user can make. Each one is a single undoable step.
use super::rows::{self, all};
use super::{edit_text, initials};
use crate::core::anchor::{Change, CharIndex};
use crate::core::model::*;
use crate::core::refi::{TYPES, count, typed};
use crate::core::{search, subtitles};
use crate::error::{AppError, Result};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Speaker {
    pub name: String,
    /// An existing case, or `None` to make one with the speaker's name.
    pub case_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Swap {
    pub find: String,
    pub replace: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Op {
    UpdateProject { name: String, description: String },
    SetCoder { user_id: String },
    SaveUser { user: User },
    DeleteUser { user_id: String },

    CreateCode { name: String, parent_id: Option<String>, colour: Option<String> },
    UpdateCode { code: Code },
    MoveCode { id: String, parent_id: Option<String>, before: Option<String> },
    SortCodes { parent_id: Option<String> },
    MergeCodes { from: Vec<String>, into: String },
    SplitCode { id: String, name: String, coding_ids: Vec<String>, keep: bool, under: bool },
    DeleteCodes { ids: Vec<String> },
    SetKey { id: String, key: Option<String> },

    /// Codes a passage. With `new_code` the code is made in the same step.
    AddCodings { place: Selection, code_ids: Vec<String>, new_code: Option<String>, new_parent: Option<String> },
    RemoveCodings { ids: Vec<String> },
    Recode { ids: Vec<String>, code_id: String },
    ResizeSelection { place: Selection },
    SetExample { coding_id: String, on: bool },
    SetComment { selection_id: String, comment: String },

    EditText { source_id: String, changes: Vec<Change> },
    AddText { source_id: String },
    AddSync { source_id: String, pos: i64, ms: i64 },
    RemoveSync { ids: Vec<String> },
    UpdateSource { id: String, name: String, description: String },
    OrderSources { ids: Vec<String> },
    DeleteSources { ids: Vec<String> },
    ReplaceNames { swaps: Vec<Swap>, source_ids: Vec<String>, whole_word: bool, match_case: bool },

    /// With `place` the memo is also linked to that passage, which may be new.
    SaveMemo {
        memo: Memo,
        #[serde(default)]
        place: Option<Selection>,
    },
    DeleteMemos { ids: Vec<String> },

    SaveCase { case: Case },
    DeleteCases { ids: Vec<String> },
    LinkCase { case_id: String, source_id: String, place: Option<Selection> },
    UnlinkCase { ids: Vec<String> },
    AssignSpeakers { source_id: String, speakers: Vec<Speaker> },
    SaveAttribute { attribute: Attribute },
    DeleteAttribute { id: String },
    SetValue { value: Value },

    SaveSet { set: Set },
    DeleteSets { ids: Vec<String> },
    SetMember { set_id: String, member: Target, on: bool },

    SaveFinding { finding: Finding },
    DeleteFindings { ids: Vec<String> },
    OrderFindings { ids: Vec<String> },
    /// Weighs passages for a finding: for, against or aside. Without a stance they are taken out.
    Weigh { finding_id: String, places: Vec<Selection>, stance: Option<String> },
    SaveEvidence { id: String, note: String },
    /// Accepts the present words of a passage that was edited after it was weighed.
    AcceptWords { id: String },
}

/// What the interface needs to know afterwards.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Done {
    pub id: Option<String>,
    pub ids: Vec<String>,
    pub count: usize,
}
impl Done {
    fn id(id: String) -> Self {
        Self { id: Some(id), count: 1, ..Default::default() }
    }
    fn count(count: usize) -> Self {
        Self { count, ..Default::default() }
    }
}

fn required(s: &str, what: &str) -> Result<String> {
    let t = s.trim();
    if t.is_empty() {
        return Err(AppError::invalid(format!("{what} needs a name.")).hint("Type a name and try again."));
    }
    Ok(t.chars().take(400).collect())
}

fn hit(n: usize, what: &str) -> Result<()> {
    if n == 0 { Err(AppError::gone(what)) } else { Ok(()) }
}

impl Op {
    /// The words shown after "Undo".
    pub fn label(&self) -> String {
        match self {
            Self::UpdateProject { .. } => "project details".into(),
            Self::SetCoder { .. } => "change of coder".into(),
            Self::SaveUser { .. } | Self::DeleteUser { .. } => "change to coders".into(),
            Self::CreateCode { name, .. } => format!("new code “{}”", name.trim()),
            Self::UpdateCode { code } => format!("change to “{}”", code.name),
            Self::MoveCode { .. } => "code move".into(),
            Self::SortCodes { .. } => "code sorting".into(),
            Self::MergeCodes { .. } => "code merge".into(),
            Self::SplitCode { .. } => "code split".into(),
            Self::DeleteCodes { ids } => format!("removal of {}", count(ids.len(), "code", "codes")),
            Self::SetKey { .. } => "code shortcut".into(),
            Self::AddCodings { .. } => "coding".into(),
            Self::RemoveCodings { .. } => "removal of coding".into(),
            Self::Recode { .. } => "recoding".into(),
            Self::ResizeSelection { .. } => "change of passage".into(),
            Self::SetExample { .. } => "example mark".into(),
            Self::SetComment { .. } => "comment".into(),
            Self::EditText { .. } => "text edit".into(),
            Self::AddText { .. } => "new transcript".into(),
            Self::AddSync { .. } | Self::RemoveSync { .. } => "time mark".into(),
            Self::UpdateSource { .. } => "source details".into(),
            Self::OrderSources { .. } => "source order".into(),
            Self::DeleteSources { ids } => format!("removal of {}", count(ids.len(), "source", "sources")),
            Self::ReplaceNames { .. } => "name replacement".into(),
            Self::SaveMemo { .. } => "memo".into(),
            Self::DeleteMemos { ids } => format!("removal of {}", count(ids.len(), "memo", "memos")),
            Self::SaveCase { .. } | Self::LinkCase { .. } | Self::UnlinkCase { .. } => "case".into(),
            Self::DeleteCases { ids } => format!("removal of {}", count(ids.len(), "case", "cases")),
            Self::AssignSpeakers { .. } => "speaker assignment".into(),
            Self::SaveAttribute { .. } | Self::DeleteAttribute { .. } => "attribute".into(),
            Self::SetValue { .. } => "attribute value".into(),
            Self::SaveFinding { .. } => "finding".into(),
            Self::DeleteFindings { ids } => format!("removal of {}", count(ids.len(), "finding", "findings")),
            Self::OrderFindings { .. } => "order of findings".into(),
            Self::Weigh { .. } | Self::SaveEvidence { .. } | Self::AcceptWords { .. } => "evidence".into(),
            Self::SaveSet { .. } | Self::SetMember { .. } | Self::DeleteSets { .. } => "theme or group".into(),
        }
    }

    pub fn run(self, db: &Connection) -> Result<Done> {
        match self {
            Self::UpdateProject { name, description } => {
                db.execute("UPDATE project SET name = ?, description = ?", params![required(&name, "The project")?, description])?;
                Ok(Done::default())
            }
            Self::SetCoder { user_id } => {
                hit(db.execute("UPDATE project SET user_id = ?1 WHERE EXISTS(SELECT 1 FROM users WHERE id = ?1)", [user_id])?, "coder")?;
                Ok(Done::default())
            }
            Self::SaveUser { mut user } => {
                user.name = required(&user.name, "The coder")?;
                if user.initials.trim().is_empty() {
                    user.initials = initials(&user.name);
                }
                user.initials = user.initials.trim().chars().take(3).collect();
                if user.id.is_empty() {
                    user.id = new_id();
                    rows::insert_user(db, &user)?;
                } else {
                    hit(db.execute("UPDATE users SET name = ?2, initials = ?3 WHERE id = ?1", params![user.id, user.name, user.initials])?, "coder")?;
                }
                Ok(Done::id(user.id))
            }
            Self::DeleteUser { user_id } => {
                let n: i64 = db.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))?;
                let current = rows::project(db)?.user_id;
                if n < 2 || current == user_id {
                    return Err(AppError::invalid("The active coder cannot be removed.").hint("Switch to another coder first."));
                }
                let used: i64 = db.query_row("SELECT COUNT(*) FROM codings WHERE user_id = ?", [&user_id], |r| r.get(0))?;
                if used > 0 {
                    return Err(AppError::invalid(format!("This coder has {}.", count(used as usize, "coding", "codings"))).hint("Remove that coding first, or keep the coder."));
                }
                db.execute("DELETE FROM users WHERE id = ?", [user_id])?;
                Ok(Done::default())
            }

            Self::CreateCode { name, parent_id, colour } => Ok(Done::id(create_code(db, &name, parent_id.as_deref(), colour)?)),
            Self::UpdateCode { code } => {
                let name = required(&code.name, "The code")?;
                hit(
                    db.execute(
                        "UPDATE codes SET name = ?2, colour = ?3, definition = ?4, use_when = ?5, avoid_when = ?6, codable = ?7 WHERE id = ?1",
                        params![code.id, name, colour_ok(&code.colour)?, code.definition, code.use_when, code.avoid_when, code.codable],
                    )?,
                    "code",
                )?;
                Ok(Done::id(code.id))
            }
            Self::MoveCode { id, parent_id, before } => {
                move_code(db, &id, parent_id.as_deref(), before.as_deref())?;
                Ok(Done::id(id))
            }
            Self::SortCodes { parent_id } => {
                let mut list: Vec<(String, String)> = all(db, "SELECT id, name FROM codes WHERE parent_id IS ?", [parent_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
                list.sort_by_key(|x| x.1.to_lowercase());
                order(db, "codes", list.iter().map(|x| x.0.as_str()))?;
                Ok(Done::count(list.len()))
            }
            Self::MergeCodes { from, into } => merge_codes(db, &from, &into),
            Self::SplitCode { id, name, coding_ids, keep, under } => {
                let old = one_code(db, &id)?;
                let parent = if under { Some(id.clone()) } else { old.parent_id.clone() };
                let new = create_code(db, &name, parent.as_deref(), under.then(|| old.colour.clone()))?;
                for c in &coding_ids {
                    if keep {
                        db.execute(
                            "INSERT INTO codings(id, selection_id, code_id, user_id, created) SELECT ?2, selection_id, ?3, user_id, ?4 FROM codings WHERE id = ?1 AND code_id = ?5",
                            params![c, new_id(), new, now(), id],
                        )?;
                    } else {
                        db.execute("UPDATE codings SET code_id = ?2 WHERE id = ?1 AND code_id = ?3", params![c, new, id])?;
                    }
                }
                Ok(Done { id: Some(new), count: coding_ids.len(), ..Default::default() })
            }
            Self::DeleteCodes { ids } => {
                let touched = with_ids(db, &ids, |id| {
                    all(
                        db,
                        "WITH RECURSIVE t(id) AS (SELECT ?1 UNION SELECT c.id FROM codes c JOIN t ON c.parent_id = t.id)
                         SELECT DISTINCT selection_id FROM codings WHERE code_id IN (SELECT id FROM t)",
                        [id],
                        |r| r.get::<_, String>(0),
                    )
                })?;
                for id in &ids {
                    db.execute("DELETE FROM codes WHERE id = ?", [id])?;
                }
                tidy(db, &touched)?;
                Ok(Done::count(ids.len()))
            }
            Self::SetKey { id, key } => {
                let key = key.filter(|k| k.len() == 1 && ('1'..='9').contains(&k.chars().next().unwrap_or(' ')));
                if let Some(k) = &key {
                    db.execute("UPDATE codes SET key = NULL WHERE key = ?", [k])?;
                }
                hit(db.execute("UPDATE codes SET key = ?2 WHERE id = ?1", params![id, key])?, "code")?;
                Ok(Done::id(id))
            }

            Self::AddCodings { place, mut code_ids, new_code, new_parent } => {
                if let Some(name) = new_code {
                    code_ids.push(match find_code(db, &name, new_parent.as_deref())? {
                        Some(id) => id,
                        None => create_code(db, &name, new_parent.as_deref(), None)?,
                    });
                }
                let user = rows::project(db)?.user_id;
                let selection = place_selection(db, place, &user)?;
                let mut ids = vec![];
                for code in &code_ids {
                    if !one_code(db, code)?.codable {
                        return Err(AppError::invalid("This code is only a heading and cannot be applied.").hint("Choose a code below it, or allow coding in its details."));
                    }
                    let old: Option<String> = db
                        .query_row("SELECT id FROM codings WHERE selection_id = ? AND code_id = ? AND user_id IS ?", params![selection, code, user], |r| r.get(0))
                        .optional()?;
                    if old.is_none() {
                        let c = Coding { id: new_id(), selection_id: selection.clone(), code_id: code.clone(), user_id: Some(user.clone()), created: now(), example: false };
                        rows::insert_coding(db, &c)?;
                        ids.push(c.id);
                    }
                }
                Ok(Done { id: Some(selection), count: ids.len(), ids })
            }
            Self::RemoveCodings { ids } => {
                let touched = with_ids(db, &ids, |id| all(db, "SELECT selection_id FROM codings WHERE id = ?", [id], |r| r.get::<_, String>(0)))?;
                for id in &ids {
                    db.execute("DELETE FROM codings WHERE id = ?", [id])?;
                }
                tidy(db, &touched)?;
                Ok(Done::count(ids.len()))
            }
            Self::Recode { ids, code_id } => {
                one_code(db, &code_id)?;
                for id in &ids {
                    db.execute("UPDATE codings SET code_id = ?2 WHERE id = ?1", params![id, code_id])?;
                }
                same_twice(db, &code_id)?;
                Ok(Done::count(ids.len()))
            }
            Self::ResizeSelection { place } => {
                let old = rows::one_selection(db, &place.id)?;
                let p = checked(db, Selection { source_id: old.source_id, ..place })?;
                db.execute(
                    "UPDATE selections SET start = ?2, end = ?3, page = ?4, x1 = ?5, y1 = ?6, x2 = ?7, y2 = ?8, t1 = ?9, t2 = ?10 WHERE id = ?1",
                    params![p.id, p.start, p.end, p.page, p.x1, p.y1, p.x2, p.y2, p.t1, p.t2],
                )?;
                Ok(Done::id(p.id))
            }
            Self::SetExample { coding_id, on } => {
                hit(db.execute("UPDATE codings SET example = ?2 WHERE id = ?1", params![coding_id, on])?, "coding")?;
                Ok(Done::id(coding_id))
            }
            Self::SetComment { selection_id, comment } => {
                hit(db.execute("UPDATE selections SET comment = ?2 WHERE id = ?1", params![selection_id, comment.trim()])?, "passage")?;
                tidy(db, std::slice::from_ref(&selection_id))?;
                Ok(Done::id(selection_id))
            }

            Self::EditText { source_id, changes } => {
                edit_text(db, &source_id, &changes)?;
                Ok(Done::id(source_id))
            }
            Self::AddText { source_id } => {
                rows::one_source(db, &source_id)?;
                db.execute("INSERT INTO source_text(source_id, text) VALUES(?, '') ON CONFLICT DO NOTHING", [&source_id])?;
                Ok(Done::id(source_id))
            }
            Self::AddSync { source_id, pos, ms } => {
                let len = text_len(db, &source_id)?;
                let pos = pos.clamp(0, len);
                // One time for each place in the text.
                db.execute("DELETE FROM sync WHERE source_id = ? AND pos = ?", params![source_id, pos])?;
                let id = new_id();
                db.execute("INSERT INTO sync(id, source_id, pos, ms) VALUES(?,?,?,?)", params![id, source_id, pos, ms.max(0)])?;
                Ok(Done::id(id))
            }
            Self::RemoveSync { ids } => {
                for id in &ids {
                    db.execute("DELETE FROM sync WHERE id = ?", [id])?;
                }
                Ok(Done::count(ids.len()))
            }
            Self::UpdateSource { id, name, description } => {
                hit(db.execute("UPDATE sources SET name = ?2, description = ?3, modified = ?4 WHERE id = ?1", params![id, required(&name, "The source")?, description, now()])?, "source")?;
                Ok(Done::id(id))
            }
            Self::OrderSources { ids } => {
                order(db, "sources", ids.iter().map(String::as_str))?;
                Ok(Done::count(ids.len()))
            }
            Self::DeleteSources { ids } => {
                // The files stay on disk so that undo works. They are cleared on the next opening.
                for id in &ids {
                    db.execute("DELETE FROM sources WHERE id = ?", [id])?;
                }
                Ok(Done::count(ids.len()))
            }
            Self::ReplaceNames { swaps, source_ids, whole_word, match_case } => {
                let mut n = 0;
                for source in &source_ids {
                    let Some(text) = text(db, source)? else { continue };
                    let changes = swap_places(&text, &swaps, whole_word, match_case);
                    if !changes.is_empty() {
                        n += changes.len();
                        edit_text(db, source, &changes)?;
                    }
                }
                Ok(Done::count(n))
            }

            Self::SaveMemo { mut memo, place } => {
                if let Some(p) = place {
                    let id = place_selection(db, p, &rows::project(db)?.user_id)?;
                    memo.links.push(Target { kind: "selection".into(), id });
                }
                memo.title = if memo.title.trim().is_empty() { "Untitled memo".into() } else { memo.title.trim().chars().take(400).collect() };
                memo.modified = now();
                let known: bool = !memo.id.is_empty() && db.query_row("SELECT EXISTS(SELECT 1 FROM memos WHERE id = ?)", [&memo.id], |r| r.get(0))?;
                if known {
                    db.execute("UPDATE memos SET title = ?2, body = ?3, modified = ?4 WHERE id = ?1", params![memo.id, memo.title, memo.body, memo.modified])?;
                    let old: Vec<Target> = all(db, "SELECT target_kind, target_id FROM memo_links WHERE memo_id = ?", [&memo.id], |r| Ok(Target { kind: r.get(0)?, id: r.get(1)? }))?;
                    for t in old.iter().filter(|t| !memo.links.contains(t)) {
                        db.execute("DELETE FROM memo_links WHERE memo_id = ? AND target_kind = ? AND target_id = ?", params![memo.id, t.kind, t.id])?;
                    }
                    for t in memo.links.iter().filter(|t| !old.contains(t)) {
                        db.execute("INSERT INTO memo_links(memo_id, target_kind, target_id) VALUES(?,?,?)", params![memo.id, t.kind, t.id])?;
                    }
                } else {
                    if memo.id.is_empty() {
                        memo.id = new_id();
                    }
                    memo.created = memo.modified.clone();
                    memo.created_by = Some(rows::project(db)?.user_id);
                    rows::insert_memo(db, &memo)?;
                }
                Ok(Done::id(memo.id))
            }
            Self::DeleteMemos { ids } => {
                let touched = with_ids(db, &ids, |id| all(db, "SELECT target_id FROM memo_links WHERE memo_id = ? AND target_kind = 'selection'", [id], |r| r.get::<_, String>(0)))?;
                for id in &ids {
                    db.execute("DELETE FROM memos WHERE id = ?", [id])?;
                }
                tidy(db, &touched)?;
                Ok(Done::count(ids.len()))
            }

            Self::SaveCase { mut case } => {
                case.name = required(&case.name, "The case")?;
                if case.id.is_empty() {
                    case.id = new_id();
                    case.sort = db.query_row("SELECT COALESCE(MAX(sort), -1) + 1 FROM cases", [], |r| r.get(0))?;
                    rows::insert_case(db, &case)?;
                } else {
                    hit(db.execute("UPDATE cases SET name = ?2, description = ?3 WHERE id = ?1", params![case.id, case.name, case.description])?, "case")?;
                }
                Ok(Done::id(case.id))
            }
            Self::DeleteCases { ids } => {
                let touched = with_ids(db, &ids, |id| all(db, "SELECT selection_id FROM case_links WHERE case_id = ? AND selection_id IS NOT NULL", [id], |r| r.get::<_, String>(0)))?;
                for id in &ids {
                    db.execute("DELETE FROM cases WHERE id = ?", [id])?;
                }
                tidy(db, &touched)?;
                Ok(Done::count(ids.len()))
            }
            Self::LinkCase { case_id, source_id, place } => {
                let user = rows::project(db)?.user_id;
                let selection_id = place.map(|p| place_selection(db, Selection { source_id: source_id.clone(), ..p }, &user)).transpose()?;
                let known: bool = db.query_row(
                    "SELECT EXISTS(SELECT 1 FROM case_links WHERE case_id = ? AND source_id = ? AND selection_id IS ?)",
                    params![case_id, source_id, selection_id],
                    |r| r.get(0),
                )?;
                if !known {
                    rows::insert_case_link(db, &CaseLink { id: new_id(), case_id: case_id.clone(), source_id, selection_id })?;
                }
                Ok(Done::id(case_id))
            }
            Self::UnlinkCase { ids } => {
                let touched = with_ids(db, &ids, |id| all(db, "SELECT selection_id FROM case_links WHERE id = ? AND selection_id IS NOT NULL", [id], |r| r.get::<_, String>(0)))?;
                for id in &ids {
                    db.execute("DELETE FROM case_links WHERE id = ?", [id])?;
                }
                tidy(db, &touched)?;
                Ok(Done::count(ids.len()))
            }
            Self::AssignSpeakers { source_id, speakers } => {
                let text = text(db, &source_id)?.ok_or_else(|| AppError::gone("text"))?;
                let turns = search::turns(&text);
                let user = rows::project(db)?.user_id;
                let mut n = 0;
                for s in speakers {
                    let case_id = match s.case_id {
                        Some(id) => id,
                        None => Self::SaveCase { case: Case { name: s.name.clone(), ..Default::default() } }.run(db)?.id.unwrap_or_default(),
                    };
                    for t in turns.iter().filter(|t| t.0 == s.name) {
                        let place = Selection { source_id: source_id.clone(), start: Some(t.1 as i64), end: Some(t.2 as i64), ..Default::default() };
                        let selection = place_selection(db, place, &user)?;
                        let link = CaseLink { id: new_id(), case_id: case_id.clone(), source_id: source_id.clone(), selection_id: Some(selection) };
                        rows::insert_case_link(db, &link)?;
                        n += 1;
                    }
                }
                Ok(Done::count(n))
            }
            Self::SaveAttribute { mut attribute } => {
                attribute.name = required(&attribute.name, "The attribute")?;
                if !TYPES.contains(&attribute.kind.as_str()) {
                    return Err(AppError::invalid("Choose a type for this attribute."));
                }
                if attribute.id.is_empty() {
                    attribute.id = new_id();
                    attribute.sort = db.query_row("SELECT COALESCE(MAX(sort), -1) + 1 FROM attributes", [], |r| r.get(0))?;
                    rows::insert_attribute(db, &attribute)?;
                } else {
                    let values: Vec<String> = all(db, "SELECT value FROM attribute_values WHERE attribute_id = ?", [&attribute.id], |r| r.get(0))?;
                    let misfits = values.iter().filter(|v| typed(&attribute.kind, v).is_none()).count();
                    if misfits > 0 {
                        return Err(AppError::invalid(format!("{} not fit this type.", count(misfits, "existing value does", "existing values do"))).hint("Correct them first, or keep the type Text."));
                    }
                    hit(
                        db.execute("UPDATE attributes SET name = ?2, type = ?3, description = ?4 WHERE id = ?1", params![attribute.id, attribute.name, attribute.kind, attribute.description])?,
                        "attribute",
                    )?;
                }
                Ok(Done::id(attribute.id))
            }
            Self::DeleteAttribute { id } => {
                hit(db.execute("DELETE FROM attributes WHERE id = ?", [&id])?, "attribute")?;
                Ok(Done::default())
            }
            Self::SetValue { mut value } => {
                let kind: String = db.query_row("SELECT type FROM attributes WHERE id = ?", [&value.attribute_id], |r| r.get(0)).optional()?.ok_or_else(|| AppError::gone("attribute"))?;
                if !value.value.trim().is_empty() {
                    value.value = typed(&kind, &value.value).ok_or_else(|| {
                        let want = match kind.as_str() {
                            "Integer" => "a whole number, such as 42",
                            "Float" => "a number, such as 2.5",
                            "Boolean" => "yes or no",
                            "Date" => "a date, such as 2026-05-31",
                            _ => "a date and time, such as 2026-05-31T14:00:00",
                        };
                        AppError::invalid(format!("“{}” does not fit this attribute.", value.value.trim())).hint(format!("Enter {want}."))
                    })?;
                } else {
                    value.value.clear();
                }
                rows::set_value(db, &value)?;
                Ok(Done::default())
            }

            Self::SaveSet { mut set } => {
                set.name = required(&set.name, if set.kind == "group" { "The group" } else { "The theme" })?;
                if set.id.is_empty() {
                    set.id = new_id();
                    set.sort = db.query_row("SELECT COALESCE(MAX(sort), -1) + 1 FROM sets", [], |r| r.get(0))?;
                    rows::insert_set(db, &set)?;
                } else {
                    hit(db.execute("UPDATE sets SET name = ?2, description = ?3 WHERE id = ?1", params![set.id, set.name, set.description])?, "theme")?;
                }
                Ok(Done::id(set.id))
            }
            Self::DeleteSets { ids } => {
                for id in &ids {
                    db.execute("DELETE FROM sets WHERE id = ?", [id])?;
                }
                Ok(Done::count(ids.len()))
            }
            Self::SetMember { set_id, member, on } => {
                if on {
                    db.execute("INSERT INTO set_members(set_id, member_kind, member_id) VALUES(?,?,?) ON CONFLICT DO NOTHING", params![set_id, member.kind, member.id])?;
                } else {
                    db.execute("DELETE FROM set_members WHERE set_id = ? AND member_kind = ? AND member_id = ?", params![set_id, member.kind, member.id])?;
                }
                Ok(Done::id(set_id))
            }

            Self::SaveFinding { mut finding } => {
                finding.claim = finding.claim.split_whitespace().collect::<Vec<_>>().join(" ");
                if finding.claim.is_empty() {
                    return Err(AppError::invalid("A finding needs a sentence.").hint("Write what you found, then try again."));
                }
                finding.modified = now();
                if finding.id.is_empty() {
                    finding.id = new_id();
                    finding.created = now();
                    finding.created_by = Some(rows::project(db)?.user_id);
                    finding.sort = db.query_row("SELECT COALESCE(MAX(sort), 0) + 1 FROM findings", [], |r| r.get(0))?;
                    rows::insert_finding(db, &finding)?;
                } else {
                    let n = db.execute(
                        "UPDATE findings SET claim = ?2, reading = ?3, modified = ?4 WHERE id = ?1 AND (claim IS NOT ?2 OR reading IS NOT ?3)",
                        params![finding.id, finding.claim, finding.reading, finding.modified],
                    )?;
                    if n == 0 {
                        hit(db.query_row("SELECT COUNT(*) FROM findings WHERE id = ?", [&finding.id], |r| r.get::<_, i64>(0))? as usize, "finding")?;
                    }
                    rows::rest_on(db, &finding)?;
                }
                Ok(Done::id(finding.id))
            }
            Self::DeleteFindings { ids } => {
                let touched = with_ids(db, &ids, |id| all(db, "SELECT selection_id FROM evidence WHERE finding_id = ?", [id], |r| r.get::<_, String>(0)))?;
                for id in &ids {
                    db.execute("DELETE FROM findings WHERE id = ?", [id])?;
                }
                tidy(db, &touched)?;
                Ok(Done::count(ids.len()))
            }
            Self::OrderFindings { ids } => {
                order(db, "findings", ids.iter().map(String::as_str))?;
                Ok(Done::count(ids.len()))
            }
            Self::Weigh { finding_id, places, stance } => {
                hit(db.query_row("SELECT COUNT(*) FROM findings WHERE id = ?", [&finding_id], |r| r.get::<_, i64>(0))? as usize, "finding")?;
                if stance.as_deref().is_some_and(|s| !matches!(s, "for" | "against" | "aside")) {
                    return Err(AppError::invalid("A quote can be for, against or set aside."));
                }
                let user = rows::project(db)?.user_id;
                let mut touched = vec![];
                for p in places {
                    let id = place_selection(db, p, &user)?;
                    match &stance {
                        Some(s) => {
                            let words = super::journal::words_of(db, &rows::one_selection(db, &id)?)?;
                            db.execute(
                                "INSERT INTO evidence(id, finding_id, selection_id, stance, words, created, created_by) VALUES(?,?,?,?,?,?,?)
                                 ON CONFLICT(finding_id, selection_id) DO UPDATE SET stance = excluded.stance, words = excluded.words",
                                params![new_id(), finding_id, id, s, words, now(), user],
                            )?;
                        }
                        None => {
                            db.execute("DELETE FROM evidence WHERE finding_id = ? AND selection_id = ?", params![finding_id, id])?;
                        }
                    }
                    touched.push(id);
                }
                tidy(db, &touched)?;
                Ok(Done { id: touched.first().cloned(), count: touched.len(), ids: touched })
            }
            Self::SaveEvidence { id, note } => {
                hit(db.execute("UPDATE evidence SET note = ?2 WHERE id = ?1", params![id, note.trim()])?, "quote")?;
                Ok(Done::id(id))
            }
            Self::AcceptWords { id } => {
                let sel: String = db.query_row("SELECT selection_id FROM evidence WHERE id = ?", [&id], |r| r.get(0)).optional()?.ok_or_else(|| AppError::gone("quote"))?;
                let words = super::journal::words_of(db, &rows::one_selection(db, &sel)?)?;
                db.execute("UPDATE evidence SET words = ?2 WHERE id = ?1", params![id, words])?;
                Ok(Done::id(id))
            }
        }
    }
}

fn with_ids(_: &Connection, ids: &[String], mut f: impl FnMut(&String) -> Result<Vec<String>>) -> Result<Vec<String>> {
    let mut out = vec![];
    for id in ids {
        out.extend(f(id)?);
    }
    Ok(out)
}

/// Removes passages that nothing points at any more.
fn tidy(db: &Connection, selections: &[String]) -> Result<()> {
    for id in selections {
        db.prepare_cached(
            "DELETE FROM selections WHERE id = ?1 AND comment = '' AND NOT EXISTS(SELECT 1 FROM codings WHERE selection_id = ?1)
             AND NOT EXISTS(SELECT 1 FROM memo_links WHERE target_id = ?1) AND NOT EXISTS(SELECT 1 FROM case_links WHERE selection_id = ?1)
             AND NOT EXISTS(SELECT 1 FROM evidence WHERE selection_id = ?1)",
        )?
        .execute([id])?;
    }
    Ok(())
}

pub fn text(db: &Connection, source: &str) -> Result<Option<String>> {
    Ok(db.query_row("SELECT text FROM source_text WHERE source_id = ?", [source], |r| r.get(0)).optional()?)
}
fn text_len(db: &Connection, source: &str) -> Result<i64> {
    // SQLite's length() stops at a zero character, which stored text never holds.
    Ok(db.query_row("SELECT length(text) FROM source_text WHERE source_id = ?", [source], |r| r.get(0)).optional()?.unwrap_or(0))
}

fn one_code(db: &Connection, id: &str) -> Result<Code> {
    rows::codes(db)?.into_iter().find(|c| c.id == id).ok_or_else(|| AppError::gone("code"))
}

fn find_code(db: &Connection, name: &str, parent: Option<&str>) -> Result<Option<String>> {
    let want = name.trim().to_lowercase();
    Ok(rows::codes(db)?.into_iter().find(|c| c.name.to_lowercase() == want && c.parent_id.as_deref() == parent).map(|c| c.id))
}

fn colour_ok(c: &str) -> Result<String> {
    let ok = c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|c| c.is_ascii_hexdigit());
    ok.then(|| c.to_lowercase()).ok_or_else(|| AppError::invalid("That is not a colour.").hint("Use six digits, such as #a8402f."))
}

pub fn create_code(db: &Connection, name: &str, parent: Option<&str>, colour: Option<String>) -> Result<String> {
    let name = required(name, "The code")?;
    if let Some(id) = find_code(db, &name, parent)? {
        let _ = id;
        return Err(AppError::invalid(format!("There is already a code “{name}” here.")).hint("Choose another name, or use the existing code."));
    }
    let codes = rows::codes(db)?;
    let colour = match colour {
        Some(c) => colour_ok(&c)?,
        // The dye used least so far, in the order of the dye list.
        None => {
            let used = |c: &str| codes.iter().filter(|x| x.colour == c).count();
            DYES.iter().map(|d| d.1).min_by_key(|c| used(c)).unwrap_or(DYES[0].1).to_string()
        }
    };
    let sort = codes.iter().filter(|c| c.parent_id.as_deref() == parent).map(|c| c.sort).fold(-1.0, f64::max) + 1.0;
    let c = Code { id: new_id(), parent_id: parent.map(str::to_string), sort, name, colour, codable: true, created: now(), ..Default::default() };
    rows::insert_code(db, &c)?;
    Ok(c.id)
}

fn order<'a>(db: &Connection, table: &str, ids: impl Iterator<Item = &'a str>) -> Result<()> {
    for (i, id) in ids.enumerate() {
        db.execute(&format!("UPDATE {table} SET sort = ?2 WHERE id = ?1"), params![id, i as f64])?;
    }
    Ok(())
}

fn move_code(db: &Connection, id: &str, parent: Option<&str>, before: Option<&str>) -> Result<()> {
    let codes = rows::codes(db)?;
    let up: HashMap<&str, Option<&str>> = codes.iter().map(|c| (c.id.as_str(), c.parent_id.as_deref())).collect();
    let mut at = parent;
    while let Some(p) = at {
        if p == id {
            return Err(AppError::invalid("A code cannot be moved into one of its own subcodes."));
        }
        at = up.get(p).copied().flatten();
    }
    db.execute("UPDATE codes SET parent_id = ?2 WHERE id = ?1", params![id, parent])?;
    let mut list: Vec<&str> = codes.iter().filter(|c| c.parent_id.as_deref() == parent && c.id != id).map(|c| c.id.as_str()).collect();
    let place = before.and_then(|b| list.iter().position(|x| *x == b)).unwrap_or(list.len());
    list.insert(place, id);
    order(db, "codes", list.into_iter())
}

/// The same coder may have the same code only once on a passage.
fn same_twice(db: &Connection, code: &str) -> Result<()> {
    db.execute(
        "DELETE FROM codings WHERE code_id = ?1 AND rowid NOT IN
         (SELECT MIN(rowid) FROM codings WHERE code_id = ?1 GROUP BY selection_id, COALESCE(user_id, ''))",
        [code],
    )?;
    Ok(())
}

fn merge_codes(db: &Connection, from: &[String], into: &str) -> Result<Done> {
    let mut target = one_code(db, into)?;
    let mut n = 0;
    for id in from.iter().filter(|id| *id != into) {
        let old = one_code(db, id)?;
        // When the target sits below the merged code it has to move out first.
        let mut at = one_code(db, into)?.parent_id;
        while let Some(p) = at {
            if p == *id {
                db.execute("UPDATE codes SET parent_id = ?2 WHERE id = ?1", params![into, old.parent_id])?;
                break;
            }
            at = one_code(db, &p)?.parent_id;
        }
        n += db.execute("UPDATE codings SET code_id = ?2 WHERE code_id = ?1", params![id, into])?;
        db.execute("UPDATE codes SET parent_id = ?2 WHERE parent_id = ?1", params![id, into])?;
        for (table, kind, owner) in [("memo_links", "target_kind = 'code' AND target_id", "memo_id"), ("set_members", "member_kind = 'code' AND member_id", "set_id"), ("finding_links", "target_kind = 'code' AND target_id", "finding_id")] {
            let col = kind.rsplit(' ').next().unwrap_or("");
            db.execute(&format!("UPDATE {table} SET {col} = ?2 WHERE {kind} = ?1 AND {owner} NOT IN (SELECT {owner} FROM {table} WHERE {kind} = ?2)"), params![id, into])?;
        }
        let join = |a: &str, b: &str| match (a.trim(), b.trim()) {
            (a, "") => a.to_string(),
            ("", b) => b.to_string(),
            (a, b) if a == b => a.to_string(),
            (a, b) => format!("{a}\n\nFrom “{}”: {b}", old.name),
        };
        target.definition = join(&target.definition, &old.definition);
        target.use_when = join(&target.use_when, &old.use_when);
        target.avoid_when = join(&target.avoid_when, &old.avoid_when);
        db.execute("DELETE FROM codes WHERE id = ?", [id])?;
    }
    db.execute("UPDATE codes SET definition = ?2, use_when = ?3, avoid_when = ?4 WHERE id = ?1", params![into, target.definition, target.use_when, target.avoid_when])?;
    same_twice(db, into)?;
    Ok(Done { id: Some(into.into()), count: n, ..Default::default() })
}

/// Checks a place against its source and drops half-given coordinates.
fn checked(db: &Connection, mut p: Selection) -> Result<Selection> {
    let s = rows::one_source(db, &p.source_id)?;
    let bad = || AppError::invalid("That passage is empty.").hint("Select some text, or draw a larger area.");
    if let (Some(a), Some(b)) = (p.start, p.end) {
        let len = text_len(db, &s.id)?;
        let (a, b) = (a.min(b).clamp(0, len), a.max(b).clamp(0, len));
        if a == b {
            return Err(bad());
        }
        (p.start, p.end) = (Some(a), Some(b));
    } else {
        (p.start, p.end) = (None, None);
    }
    match p.region() {
        Some((_, x1, y1, x2, y2)) => {
            let (w, h) = (s.width.unwrap_or(i64::from(i32::MAX)) as f64, s.height.unwrap_or(i64::from(i32::MAX)) as f64);
            let c = |v: f64, m: f64| if s.kind == "image" { v.clamp(0.0, m).round() } else { v.round() };
            let r = [c(x1, w), c(y1, h), c(x2, w), c(y2, h)];
            if r[2] - r[0] < 1.0 || r[3] - r[1] < 1.0 {
                return Err(bad());
            }
            [p.x1, p.y1, p.x2, p.y2] = r.map(Some);
        }
        None => (p.x1, p.y1, p.x2, p.y2) = (None, None, None, None),
    }
    if let (Some(a), Some(b)) = (p.t1, p.t2) {
        let most = s.duration_ms.unwrap_or(i64::MAX);
        let (a, b) = (a.min(b).clamp(0, most), a.max(b).clamp(0, most));
        if b - a < 50 {
            return Err(bad());
        }
        (p.t1, p.t2) = (Some(a), Some(b));
    } else {
        (p.t1, p.t2) = (None, None);
    }
    Ok(p)
}

/// Uses the stored passage when the same place was marked before.
fn place_selection(db: &Connection, p: Selection, user: &str) -> Result<String> {
    if !p.id.is_empty() {
        return Ok(rows::one_selection(db, &p.id)?.id);
    }
    let mut p = checked(db, p)?;
    let old: Option<String> = db
        .prepare_cached(
            "SELECT id FROM selections WHERE source_id = ? AND start IS ? AND end IS ? AND page IS ? AND x1 IS ? AND y1 IS ? AND x2 IS ? AND y2 IS ? AND t1 IS ? AND t2 IS ?",
        )?
        .query_row(params![p.source_id, p.start, p.end, p.page, p.x1, p.y1, p.x2, p.y2, p.t1, p.t2], |r| r.get(0))
        .optional()?;
    if let Some(id) = old {
        return Ok(id);
    }
    p.id = new_id();
    p.created = now();
    p.created_by = Some(user.into());
    p.name.clear();
    p.comment.clear();
    rows::insert_selection(db, &p)?;
    Ok(p.id)
}

/// Every place to replace, longest name first so that "Anna" wins over "Ann".
pub fn swap_places(text: &str, swaps: &[Swap], whole_word: bool, match_case: bool) -> Vec<Change> {
    let mut list: Vec<&Swap> = swaps.iter().filter(|s| !s.find.trim().is_empty() && s.find.trim() != s.replace.trim()).collect();
    list.sort_by_key(|s| std::cmp::Reverse(s.find.trim().chars().count()));
    let mut taken: Vec<(usize, usize)> = vec![];
    let mut out: Vec<Change> = vec![];
    for s in list {
        for (a, b) in search::places(text, &s.find, whole_word, match_case) {
            if !taken.iter().any(|t| a < t.1 && t.0 < b) {
                taken.push((a, b));
                out.push(Change { from: a, to: b, insert: s.replace.trim().into() });
            }
        }
    }
    out.sort_by_key(|c| c.from);
    out
}

/// Speakers named in a text with the number of their turns, in order of appearance.
pub fn speakers(text: &str) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = vec![];
    for (name, ..) in search::turns(text) {
        match out.iter_mut().find(|x| x.0 == name) {
            Some(x) => x.1 += 1,
            None => out.push((name, 1)),
        }
    }
    // A label used once is more often a heading than a person.
    if out.iter().any(|x| x.1 > 1) {
        out.retain(|x| x.1 > 1);
    }
    out
}

/// Adds the coding of a colleague's copy of this project. Texts must be the same word for
/// word; where they are not, the source is left out and named in the result.
pub fn merge_project(db: &Connection, other: &Whole, own: &Whole) -> Result<(Done, Vec<String>)> {
    let mut notes = vec![];
    // Coders.
    let mut users: HashMap<&str, String> = HashMap::new();
    for u in &other.users {
        let used = other.codings.iter().any(|c| c.user_id.as_deref() == Some(&u.id));
        match own.users.iter().find(|x| x.id == u.id).or_else(|| own.users.iter().find(|x| x.name.to_lowercase() == u.name.to_lowercase())) {
            Some(x) => {
                users.insert(&u.id, x.id.clone());
            }
            None if used => {
                rows::insert_user(db, u)?;
                users.insert(&u.id, u.id.clone());
            }
            None => {}
        }
    }
    // Codes: by GUID, then by path of names.
    let path = |list: &[Code], c: &Code| {
        let mut names = vec![c.name.trim().to_lowercase()];
        let mut at = c.parent_id.clone();
        while let Some(p) = at.and_then(|p| list.iter().find(|x| x.id == p)) {
            names.push(p.name.trim().to_lowercase());
            at = p.parent_id.clone();
        }
        names
    };
    let known: HashMap<Vec<String>, &str> = own.codes.iter().map(|c| (path(&own.codes, c), c.id.as_str())).collect();
    let mut codes: HashMap<&str, String> = HashMap::new();
    let mut new_codes = 0;
    for c in &other.codes {
        if let Some(x) = own.codes.iter().find(|x| x.id == c.id).map(|x| x.id.as_str()).or_else(|| known.get(&path(&other.codes, c)).copied()) {
            codes.insert(&c.id, x.into());
        } else {
            let parent_id = c.parent_id.as_ref().and_then(|p| codes.get(p.as_str()).cloned());
            rows::insert_code(db, &Code { parent_id, key: None, sort: 1000.0 + c.sort, ..c.clone() })?;
            codes.insert(&c.id, c.id.clone());
            new_codes += 1;
        }
    }
    // Sources.
    let mut sources: HashMap<&str, &str> = HashMap::new();
    for s in &other.sources {
        let text = other.bodies.get(&s.id).and_then(|b| b.text.as_ref());
        let same = |x: &Source| x.kind == s.kind && own.bodies.get(&x.id).and_then(|b| b.text.as_ref()) == text;
        let by_id = own.sources.iter().find(|x| x.id == s.id);
        let found = by_id.filter(|x| same(x)).or_else(|| own.sources.iter().find(|x| same(x) && (text.is_some_and(|t| !t.is_empty()) || x.name == s.name)));
        match found {
            Some(x) => {
                sources.insert(&s.id, &x.id);
            }
            None if other.selections.iter().any(|x| x.source_id == s.id) => {
                notes.push(if by_id.is_some() {
                    format!("“{}” was left out because its text is different in the two copies.", s.name)
                } else {
                    format!("“{}” was left out because this project does not have it.", s.name)
                });
            }
            None => {}
        }
    }
    // Passages and codings.
    let fallback = rows::project(db)?.user_id;
    let mut have: HashSet<(String, String, String)> =
        own.codings.iter().map(|c| (c.selection_id.clone(), c.code_id.clone(), c.user_id.clone().unwrap_or_default())).collect();
    let mut ids: HashSet<String> = own.codings.iter().map(|c| c.id.clone()).chain(own.selections.iter().map(|s| s.id.clone())).collect();
    let mut by_selection: HashMap<&str, Vec<&Coding>> = HashMap::new();
    for c in &other.codings {
        by_selection.entry(&c.selection_id).or_default().push(c);
    }
    let mut added = 0;
    for s in &other.selections {
        let (Some(source), Some(list)) = (sources.get(s.source_id.as_str()), by_selection.get(s.id.as_str())) else { continue };
        let mut selection: Option<String> = None;
        for c in list {
            let Some(code_id) = codes.get(c.code_id.as_str()) else { continue };
            let user = c.user_id.as_deref().and_then(|u| users.get(u)).cloned().unwrap_or_else(|| fallback.clone());
            let sel = match &selection {
                Some(x) => x.clone(),
                None => {
                    let x = place_selection(db, Selection { id: String::new(), source_id: source.to_string(), ..s.clone() }, &user)?;
                    selection = Some(x.clone());
                    x
                }
            };
            if have.insert((sel.clone(), code_id.clone(), user.clone())) {
                let id = if ids.insert(c.id.clone()) { c.id.clone() } else { new_id() };
                rows::insert_coding(db, &Coding { id, selection_id: sel, code_id: code_id.clone(), user_id: Some(user), ..(*c).clone() })?;
                added += 1;
            }
        }
    }
    if new_codes > 0 {
        notes.push(format!("{} added to the codebook.", count(new_codes, "code was", "codes were")));
    }
    Ok((Done::count(added), notes))
}

/// Adds the codes of a codebook file that this project does not have yet.
pub fn merge_codebook(db: &Connection, codes: &[Code], sets: &[Set]) -> Result<usize> {
    let own = rows::load(db, false)?;
    let other = Whole { codes: codes.to_vec(), ..Default::default() };
    let before = own.codes.len();
    merge_project(db, &other, &own)?;
    let after = rows::codes(db)?;
    // Definitions fill gaps but never replace what is written here.
    for c in codes {
        if let Some(x) = after.iter().find(|x| x.id == c.id).filter(|x| x.definition.is_empty() && !c.definition.is_empty()) {
            db.execute("UPDATE codes SET definition = ?2, use_when = ?3, avoid_when = ?4 WHERE id = ?1", params![x.id, c.definition, c.use_when, c.avoid_when])?;
        }
    }
    for s in sets.iter().filter(|s| !own.sets.iter().any(|x| x.id == s.id)) {
        let members = s.members.iter().filter(|m| after.iter().any(|c| c.id == m.id)).cloned().collect();
        rows::insert_set(db, &Set { members, ..s.clone() })?;
    }
    Ok(after.len() - before)
}

/// Marks found times in a transcript that has none yet.
pub fn sync_from_text(text: &str) -> Vec<Sync> {
    subtitles::times_in(text)
}

/// Used by checks: every text position must lie inside its text.
pub fn positions_are_sound(db: &Connection) -> Result<bool> {
    for s in rows::sources(db)? {
        let len = text(db, &s.id)?.map_or(0, |t| CharIndex::new(&t).len) as i64;
        for x in rows::selections(db, Some(&s.id))? {
            if let (Some(a), Some(b)) = (x.start, x.end)
                && !(0 <= a && a < b && b <= len)
            {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Store;

    struct Temp(std::path::PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    const TEXT: &str = "Ana: I like old tools 😀.\nBen: Anna and Ann mend.\nAna: Yes.";

    fn store(name: &str) -> (Temp, Store) {
        let dir = std::env::temp_dir().join(format!("themeloom-ops-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let user = User { id: "u1".into(), name: "Ida Brandt".into(), initials: "IB".into() };
        let mut w = Whole { users: vec![user], ..Default::default() };
        w.project = Project { id: "p".into(), name: "P".into(), created: now(), modified: now(), user_id: "u1".into(), ..Default::default() };
        w.sources.push(Source { id: "s".into(), kind: "text".into(), name: "S".into(), created: now(), modified: now(), ..Default::default() });
        w.bodies.insert("s".into(), SourceBody { text: Some(TEXT.into()), ..Default::default() });
        let s = Store::create(&dir, &w).unwrap();
        (Temp(dir), s)
    }
    fn go(s: &mut Store, op: Op) -> Done {
        let label = op.label();
        s.step(&label, |db| op.run(db)).unwrap()
    }
    fn code(s: &mut Store, name: &str, parent: Option<&str>) -> String {
        go(s, Op::CreateCode { name: name.into(), parent_id: parent.map(Into::into), colour: None }).id.unwrap()
    }
    fn mark(s: &mut Store, a: i64, b: i64, codes: &[&str]) -> Done {
        let place = Selection { source_id: "s".into(), start: Some(a), end: Some(b), ..Default::default() };
        go(s, Op::AddCodings { place, code_ids: codes.iter().map(|c| c.to_string()).collect(), new_code: None, new_parent: None })
    }

    fn journal(s: &Store) -> Vec<Entry> {
        rows::journal(&s.db).unwrap()
    }

    #[test]
    fn evidence_holds_its_passage_and_notices_edits() {
        let (_t, mut s) = store("evidence");
        let a = code(&mut s, "A", None);
        let rests = vec![Target { kind: "code".into(), id: a.clone() }];
        let f = s.mutate(Op::SaveFinding { finding: Finding { claim: "  Tools   matter ".into(), rests, ..Default::default() } }).unwrap().id.unwrap();
        let sel = mark(&mut s, 5, 24, &[&a]).id.unwrap();
        let free = Selection { source_id: "s".into(), start: Some(50), end: Some(54), ..Default::default() };
        s.mutate(Op::Weigh { finding_id: f.clone(), places: vec![Selection { id: sel.clone(), source_id: "s".into(), ..Default::default() }, free], stance: Some("for".into()) }).unwrap();
        // Taking the code off leaves the evidence where it is.
        let ids = rows::codings(&s.db, None).unwrap().into_iter().map(|c| c.id).collect();
        go(&mut s, Op::RemoveCodings { ids });
        assert_eq!((rows::evidence(&s.db).unwrap().len(), rows::selections(&s.db, None).unwrap().len()), (2, 2));
        go(&mut s, Op::EditText { source_id: "s".into(), changes: vec![Change { from: 12, to: 15, insert: "good".into() }] });
        let snap = s.snapshot().unwrap();
        let ctx = crate::core::analysis::Ctx::new(&snap.whole, &snap.docs);
        let story = ctx.story(&f).unwrap();
        assert_eq!(story.finding.claim, "Tools matter");
        assert_eq!(story.weighed.iter().map(|x| x.changed).collect::<Vec<_>>(), [true, false]);
        let id = story.weighed[0].evidence.id.clone();
        s.mutate(Op::AcceptWords { id }).unwrap();
        // Without evidence nothing points at the passages any more.
        s.mutate(Op::DeleteFindings { ids: vec![f] }).unwrap();
        assert!(rows::selections(&s.db, None).unwrap().is_empty());
        s.undo().unwrap();
        assert_eq!((rows::evidence(&s.db).unwrap().len(), rows::findings(&s.db).unwrap()[0].rests.len()), (2, 1));
    }

    #[test]
    fn the_journal_says_what_was_decided_and_marks_what_was_undone() {
        let (_t, mut s) = store("journal");
        let a = s.mutate(Op::CreateCode { name: "Tools".into(), parent_id: None, colour: None }).unwrap().id.unwrap();
        let b = s.mutate(Op::CreateCode { name: "Care".into(), parent_id: None, colour: None }).unwrap().id.unwrap();
        let place = Selection { source_id: "s".into(), start: Some(5), end: Some(24), ..Default::default() };
        s.mutate(Op::AddCodings { place, code_ids: vec![a.clone()], new_code: None, new_parent: None }).unwrap();
        let mut c = one_code(&s.db, &b).unwrap();
        c.colour = "#33497f".into();
        s.mutate(Op::UpdateCode { code: c.clone() }).unwrap();
        c.definition = "Looking after things".into();
        s.mutate(Op::UpdateCode { code: c }).unwrap();
        s.mutate(Op::MergeCodes { from: vec![a.clone()], into: b.clone() }).unwrap();
        let j = journal(&s);
        let what: Vec<&str> = j.iter().map(|e| e.what.as_str()).collect();
        assert_eq!(what, ["Made the code “Tools”.", "Made the code “Care”.", "Coded “I like old tools 😀.” (S) as “Tools”.", "Added the definition of “Care”.", "Merged “Tools” into “Care”. 1 quote moved."]);
        assert_eq!((j[3].now.as_str(), j[4].user.as_str()), ("Looking after things", "Ida Brandt"));
        // The coding remembers its old name.
        let was = rows::earlier(&s.db).unwrap();
        assert_eq!((was.len(), was[0].was.as_str()), (1, "Tools"));
        let snap = s.snapshot().unwrap();
        let ctx = crate::core::analysis::Ctx::new(&snap.whole, &snap.docs);
        assert!(ctx.with_merged([b.clone()]).contains(&a));
        s.undo().unwrap();
        assert!(rows::earlier(&s.db).unwrap().is_empty() && journal(&s)[4].undone);
        s.redo().unwrap();
        assert!(rows::earlier(&s.db).unwrap().len() == 1 && !journal(&s)[4].undone);
        s.give_reason(5, "Same thing").unwrap();
        s.undo().unwrap();
        assert_eq!(journal(&s)[4].reason, "Same thing");
        assert!(s.give_reason(99, "x").is_err());
    }

    #[test]
    fn projects_of_the_first_version_are_upgraded_in_place() {
        let (t, mut s) = store("upgrade");
        code(&mut s, "Kept", None);
        s.close();
        let path = t.0.join(crate::db::FILE);
        let db = Connection::open(&path).unwrap();
        db.execute_batch("DROP TRIGGER code_gone_2; DROP TRIGGER set_gone_2; DROP TABLE evidence; DROP TABLE finding_links; DROP TABLE findings; DROP TABLE journal_about; DROP TABLE journal; DROP TABLE coding_log; PRAGMA user_version = 1;").unwrap();
        // Read without an upgrade, as saved versions are.
        assert_eq!(rows::load(&db, true).unwrap().codes.len(), 1);
        drop(db);
        let mut s = Store::open(&t.0).unwrap();
        assert_eq!(rows::codes(&s.db).unwrap()[0].name, "Kept");
        s.mutate(Op::SaveFinding { finding: Finding { claim: "New".into(), ..Default::default() } }).unwrap();
        assert_eq!(journal(&s).len(), 1);
    }

    #[test]
    fn coding_reuses_passages_and_cleans_up() {
        let (_t, mut s) = store("coding");
        let (a, b) = (code(&mut s, "A", None), code(&mut s, "B", None));
        let one = mark(&mut s, 5, 12, &[&a]);
        let two = mark(&mut s, 12, 5, &[&a, &b]);
        assert_eq!((one.id.clone(), two.count), (two.id.clone(), 1));
        assert_eq!(rows::selections(&s.db, None).unwrap().len(), 1);
        go(&mut s, Op::RemoveCodings { ids: one.ids });
        assert_eq!(rows::selections(&s.db, None).unwrap().len(), 1);
        go(&mut s, Op::RemoveCodings { ids: two.ids });
        assert_eq!(rows::selections(&s.db, None).unwrap().len(), 0);
        s.undo().unwrap();
        s.undo().unwrap();
        assert_eq!(rows::codings(&s.db, None).unwrap().len(), 2);
        let empty = Op::AddCodings { place: Selection { source_id: "s".into(), start: Some(3), end: Some(3), ..Default::default() }, code_ids: vec![a], new_code: None, new_parent: None };
        assert!(s.step("x", |db| empty.run(db)).is_err());
        assert_eq!(s.history().undo.as_deref(), Some("coding"));
    }

    #[test]
    fn merge_split_move_and_undo() {
        let (_t, mut s) = store("merge");
        let a = code(&mut s, "A", None);
        let b = code(&mut s, "B", Some(&a));
        let c = code(&mut s, "C", Some(&b));
        mark(&mut s, 0, 5, &[&a, &b, &c]);
        mark(&mut s, 5, 9, &[&b]);
        go(&mut s, Op::SaveSet { set: Set { name: "T".into(), kind: "theme".into(), members: vec![Target { kind: "code".into(), id: a.clone() }], ..Default::default() } });
        let before = rows::load(&s.db, true).unwrap();
        // Merging a parent into its own grandchild.
        go(&mut s, Op::MergeCodes { from: vec![a.clone(), b.clone()], into: c.clone() });
        let w = rows::load(&s.db, true).unwrap();
        assert_eq!(w.codes.len(), 1);
        assert_eq!(w.codes[0].parent_id, None);
        assert_eq!(w.codings.len(), 2);
        assert_eq!(w.sets[0].members[0].id, c);
        s.undo().unwrap();
        assert_eq!(rows::load(&s.db, true).unwrap().codings, before.codings);
        assert_eq!(rows::load(&s.db, true).unwrap().codes, before.codes);
        // Cycles are refused.
        assert!(s.step("m", |db| Op::MoveCode { id: a.clone(), parent_id: Some(c.clone()), before: None }.run(db)).is_err());
        let coding = rows::codings(&s.db, None).unwrap().into_iter().filter(|x| x.code_id == b).map(|x| x.id).collect::<Vec<_>>();
        let new = go(&mut s, Op::SplitCode { id: b.clone(), name: "B2".into(), coding_ids: vec![coding[0].clone()], keep: false, under: false }).id.unwrap();
        let w = rows::load(&s.db, true).unwrap();
        assert_eq!(w.codings.iter().filter(|x| x.code_id == new).count(), 1);
        assert_eq!(w.codings.iter().filter(|x| x.code_id == b).count(), 1);
        go(&mut s, Op::MoveCode { id: new.clone(), parent_id: None, before: Some(a.clone()) });
        let top: Vec<_> = rows::codes(&s.db).unwrap().into_iter().filter(|x| x.parent_id.is_none()).map(|x| x.id).collect();
        assert_eq!(top, [new, a]);
    }

    #[test]
    fn pseudonyms_keep_coding_on_the_same_words() {
        let (_t, mut s) = store("names");
        let a = code(&mut s, "A", None);
        let from = TEXT.chars().position(|c| c == 'B').unwrap() as i64;
        mark(&mut s, from, from + 13, &[&a]); // "Ben: Anna and"
        mark(&mut s, from + 5, from + 9, &[&a]); // "Anna"
        let swaps = vec![Swap { find: "Ann".into(), replace: "Bea".into() }, Swap { find: "Anna".into(), replace: "Margarethe".into() }, Swap { find: "ana".into(), replace: "P1".into() }];
        let n = go(&mut s, Op::ReplaceNames { swaps, source_ids: vec!["s".into()], whole_word: true, match_case: false }).count;
        assert_eq!(n, 4);
        let t = text(&s.db, "s").unwrap().unwrap();
        assert_eq!(t, "P1: I like old tools 😀.\nBen: Margarethe and Bea mend.\nP1: Yes.");
        let got: Vec<String> = rows::selections(&s.db, None).unwrap().iter().map(|x| t.chars().skip(x.start.unwrap() as usize).take((x.end.unwrap() - x.start.unwrap()) as usize).collect()).collect();
        assert_eq!(got, ["Ben: Margarethe and", "Margarethe"]);
        assert!(positions_are_sound(&s.db).unwrap());
        s.undo().unwrap();
        assert_eq!(text(&s.db, "s").unwrap().unwrap(), TEXT);
    }

    #[test]
    fn speakers_become_cases() {
        let (_t, mut s) = store("speakers");
        assert_eq!(speakers(TEXT), [("Ana".to_string(), 2)]);
        let done = go(&mut s, Op::AssignSpeakers { source_id: "s".into(), speakers: vec![Speaker { name: "Ana".into(), case_id: None }] });
        assert_eq!(done.count, 2);
        let links = rows::case_links(&s.db).unwrap();
        assert!(links.iter().all(|l| l.selection_id.is_some()));
        let case = links[0].case_id.clone();
        go(&mut s, Op::DeleteCases { ids: vec![case] });
        assert!(rows::selections(&s.db, None).unwrap().is_empty());
    }

    #[test]
    fn values_must_fit_their_type() {
        let (_t, mut s) = store("values");
        let id = go(&mut s, Op::SaveAttribute { attribute: Attribute { name: "Age".into(), kind: "Integer".into(), ..Default::default() } }).id.unwrap();
        let v = |x: &str| Op::SetValue { value: Value { attribute_id: id.clone(), target_kind: "source".into(), target_id: "s".into(), value: x.into() } };
        go(&mut s, v(" 42 "));
        assert_eq!(rows::values(&s.db).unwrap()[0].value, "42");
        assert!(s.step("v", |db| v("old").run(db)).is_err());
        go(&mut s, v(""));
        assert!(rows::values(&s.db).unwrap().is_empty());
    }

    #[test]
    fn a_colleagues_copy_adds_only_new_coding() {
        let (_t, mut s) = store("mine");
        let a = code(&mut s, "A", None);
        mark(&mut s, 0, 5, &[&a]);
        let own = rows::load(&s.db, true).unwrap();
        let mut other = own.clone();
        other.users.push(User { id: "u2".into(), name: "Tomás".into(), initials: "T".into() });
        // The same code under another GUID, and one that is new here.
        other.codes[0].id = "zz".into();
        other.codes.push(Code { id: "new".into(), name: "New".into(), colour: "#111111".into(), codable: true, created: now(), ..Default::default() });
        other.codings = vec![
            Coding { id: "k1".into(), selection_id: other.selections[0].id.clone(), code_id: "zz".into(), user_id: Some("u2".into()), created: now(), example: false },
            Coding { id: "k2".into(), selection_id: other.selections[0].id.clone(), code_id: "new".into(), user_id: Some("u2".into()), created: now(), example: false },
            own.codings[0].clone(),
        ];
        other.codings[2].code_id = "zz".into();
        let (done, notes) = s.step("merge", |db| merge_project(db, &other, &own)).unwrap();
        assert_eq!((done.count, notes.len()), (2, 1));
        assert_eq!(rows::selections(&s.db, None).unwrap().len(), 1);
        assert_eq!(rows::codes(&s.db).unwrap().len(), 2);
        // Doing it again changes nothing.
        let own = rows::load(&s.db, true).unwrap();
        let (done, _) = s.step("merge", |db| merge_project(db, &other, &own)).unwrap();
        assert_eq!(done.count, 0);
        // A changed text is refused, not guessed at.
        other.bodies.get_mut("s").unwrap().text = Some("other".into());
        let (_, notes) = s.step("merge", |db| merge_project(db, &other, &own)).unwrap();
        assert!(notes[0].contains("different"));
    }
}
