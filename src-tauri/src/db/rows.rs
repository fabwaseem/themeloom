// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Reading and writing the plain records.
use crate::core::model::*;
use crate::error::Result;
use rusqlite::{Connection, OptionalExtension, Row, params};
use std::collections::HashMap;

pub fn all<T>(db: &Connection, sql: &str, p: impl rusqlite::Params, f: impl FnMut(&Row) -> rusqlite::Result<T>) -> Result<Vec<T>> {
    Ok(db.prepare_cached(sql)?.query_map(p, f)?.collect::<rusqlite::Result<_>>()?)
}

pub fn project(db: &Connection) -> Result<Project> {
    Ok(db.query_row("SELECT id, name, description, created, modified, user_id, sample FROM project", [], |r| {
        Ok(Project {
            id: r.get(0)?,
            name: r.get(1)?,
            description: r.get(2)?,
            created: r.get(3)?,
            modified: r.get(4)?,
            user_id: r.get(5)?,
            sample: r.get(6)?,
        })
    })?)
}

pub fn users(db: &Connection) -> Result<Vec<User>> {
    all(db, "SELECT id, name, initials FROM users ORDER BY rowid", [], |r| Ok(User { id: r.get(0)?, name: r.get(1)?, initials: r.get(2)? }))
}

const SOURCE: &str = "SELECT id, kind, name, description, file, original_name, created, modified, created_by, sort, width, height, duration_ms, pages FROM sources";

fn source(r: &Row) -> rusqlite::Result<Source> {
    Ok(Source {
        id: r.get(0)?,
        kind: r.get(1)?,
        name: r.get(2)?,
        description: r.get(3)?,
        file: r.get(4)?,
        original_name: r.get(5)?,
        created: r.get(6)?,
        modified: r.get(7)?,
        created_by: r.get(8)?,
        sort: r.get(9)?,
        width: r.get(10)?,
        height: r.get(11)?,
        duration_ms: r.get(12)?,
        pages: r.get(13)?,
    })
}
pub fn sources(db: &Connection) -> Result<Vec<Source>> {
    all(db, &format!("{SOURCE} ORDER BY sort, name COLLATE NOCASE"), [], source)
}
pub fn one_source(db: &Connection, id: &str) -> Result<Source> {
    db.query_row(&format!("{SOURCE} WHERE id = ?"), [id], source).optional()?.ok_or_else(|| crate::error::AppError::gone("source"))
}

pub fn body(db: &Connection, id: &str, with_text: bool) -> Result<SourceBody> {
    Ok(SourceBody {
        text: if with_text { db.query_row("SELECT text FROM source_text WHERE source_id = ?", [id], |r| r.get(0)).optional()? } else { None },
        pages: all(db, "SELECT page, start, end, w, h FROM pages WHERE source_id = ? ORDER BY page", [id], |r| {
            Ok(Page { page: r.get(0)?, start: r.get(1)?, end: r.get(2)?, w: r.get(3)?, h: r.get(4)? })
        })?,
        sync: all(db, "SELECT id, pos, ms FROM sync WHERE source_id = ? ORDER BY pos, ms", [id], |r| Ok(Sync { id: r.get(0)?, pos: r.get(1)?, ms: r.get(2)? }))?,
        marks: all(db, "SELECT start, end, kind FROM marks WHERE source_id = ? ORDER BY start, end", [id], |r| {
            Ok(Mark { start: r.get(0)?, end: r.get(1)?, kind: r.get(2)? })
        })?,
    })
}

pub fn codes(db: &Connection) -> Result<Vec<Code>> {
    all(
        db,
        "SELECT id, parent_id, sort, name, colour, definition, use_when, avoid_when, codable, key, created FROM codes ORDER BY sort, name COLLATE NOCASE",
        [],
        |r| {
            Ok(Code {
                id: r.get(0)?,
                parent_id: r.get(1)?,
                sort: r.get(2)?,
                name: r.get(3)?,
                colour: r.get(4)?,
                definition: r.get(5)?,
                use_when: r.get(6)?,
                avoid_when: r.get(7)?,
                codable: r.get(8)?,
                key: r.get(9)?,
                created: r.get(10)?,
            })
        },
    )
}

const SELECTION: &str = "SELECT id, source_id, start, end, page, x1, y1, x2, y2, t1, t2, name, comment, created, created_by FROM selections";

fn selection(r: &Row) -> rusqlite::Result<Selection> {
    Ok(Selection {
        id: r.get(0)?,
        source_id: r.get(1)?,
        start: r.get(2)?,
        end: r.get(3)?,
        page: r.get(4)?,
        x1: r.get(5)?,
        y1: r.get(6)?,
        x2: r.get(7)?,
        y2: r.get(8)?,
        t1: r.get(9)?,
        t2: r.get(10)?,
        name: r.get(11)?,
        comment: r.get(12)?,
        created: r.get(13)?,
        created_by: r.get(14)?,
    })
}
pub fn selections(db: &Connection, source: Option<&str>) -> Result<Vec<Selection>> {
    match source {
        Some(s) => all(db, &format!("{SELECTION} WHERE source_id = ? ORDER BY start, end, t1, page, rowid"), [s], selection),
        None => all(db, &format!("{SELECTION} ORDER BY source_id, start, end, t1, page, rowid"), [], selection),
    }
}
pub fn one_selection(db: &Connection, id: &str) -> Result<Selection> {
    db.query_row(&format!("{SELECTION} WHERE id = ?"), [id], selection).optional()?.ok_or_else(|| crate::error::AppError::gone("passage"))
}

fn coding(r: &Row) -> rusqlite::Result<Coding> {
    Ok(Coding { id: r.get(0)?, selection_id: r.get(1)?, code_id: r.get(2)?, user_id: r.get(3)?, created: r.get(4)?, example: r.get(5)? })
}
pub fn codings(db: &Connection, source: Option<&str>) -> Result<Vec<Coding>> {
    const COLS: &str = "SELECT c.id, c.selection_id, c.code_id, c.user_id, c.created, c.example FROM codings c";
    match source {
        Some(s) => all(db, &format!("{COLS} JOIN selections s ON s.id = c.selection_id WHERE s.source_id = ? ORDER BY c.rowid"), [s], coding),
        None => all(db, &format!("{COLS} ORDER BY c.rowid"), [], coding),
    }
}

fn target(r: &Row) -> rusqlite::Result<(String, Target)> {
    Ok((r.get(0)?, Target { kind: r.get(1)?, id: r.get(2)? }))
}
fn grouped(list: Vec<(String, Target)>) -> HashMap<String, Vec<Target>> {
    let mut m: HashMap<String, Vec<Target>> = HashMap::new();
    for (k, t) in list {
        m.entry(k).or_default().push(t);
    }
    m
}

pub fn memos(db: &Connection) -> Result<Vec<Memo>> {
    let mut links = grouped(all(db, "SELECT memo_id, target_kind, target_id FROM memo_links ORDER BY id", [], target)?);
    let mut memos = all(db, "SELECT id, title, body, created, modified, created_by FROM memos ORDER BY modified DESC, rowid", [], |r| {
        Ok(Memo { id: r.get(0)?, title: r.get(1)?, body: r.get(2)?, created: r.get(3)?, modified: r.get(4)?, created_by: r.get(5)?, links: vec![] })
    })?;
    for m in &mut memos {
        m.links = links.remove(&m.id).unwrap_or_default();
    }
    Ok(memos)
}

pub fn cases(db: &Connection) -> Result<Vec<Case>> {
    all(db, "SELECT id, name, description, sort FROM cases ORDER BY sort, name COLLATE NOCASE", [], |r| {
        Ok(Case { id: r.get(0)?, name: r.get(1)?, description: r.get(2)?, sort: r.get(3)? })
    })
}
pub fn case_links(db: &Connection) -> Result<Vec<CaseLink>> {
    all(db, "SELECT id, case_id, source_id, selection_id FROM case_links ORDER BY rowid", [], |r| {
        Ok(CaseLink { id: r.get(0)?, case_id: r.get(1)?, source_id: r.get(2)?, selection_id: r.get(3)? })
    })
}
pub fn attributes(db: &Connection) -> Result<Vec<Attribute>> {
    all(db, "SELECT id, name, type, description, sort FROM attributes ORDER BY sort, rowid", [], |r| {
        Ok(Attribute { id: r.get(0)?, name: r.get(1)?, kind: r.get(2)?, description: r.get(3)?, sort: r.get(4)? })
    })
}
pub fn values(db: &Connection) -> Result<Vec<Value>> {
    all(db, "SELECT attribute_id, target_kind, target_id, value FROM attribute_values ORDER BY id", [], |r| {
        Ok(Value { attribute_id: r.get(0)?, target_kind: r.get(1)?, target_id: r.get(2)?, value: r.get(3)? })
    })
}
pub fn sets(db: &Connection) -> Result<Vec<Set>> {
    let mut members = grouped(all(db, "SELECT set_id, member_kind, member_id FROM set_members ORDER BY id", [], target)?);
    let mut sets = all(db, "SELECT id, name, description, kind, sort FROM sets ORDER BY sort, rowid", [], |r| {
        Ok(Set { id: r.get(0)?, name: r.get(1)?, description: r.get(2)?, kind: r.get(3)?, sort: r.get(4)?, members: vec![] })
    })?;
    for s in &mut sets {
        s.members = members.remove(&s.id).unwrap_or_default();
    }
    Ok(sets)
}
pub fn links(db: &Connection) -> Result<Vec<Link>> {
    all(db, "SELECT id, name, direction, colour, origin, target FROM links ORDER BY rowid", [], |r| {
        Ok(Link { id: r.get(0)?, name: r.get(1)?, direction: r.get(2)?, colour: r.get(3)?, origin: r.get(4)?, target: r.get(5)? })
    })
}

/// Backups of older versions are read without being upgraded and have no such tables.
fn has_findings(db: &Connection) -> Result<bool> {
    Ok(db.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name = 'findings')", [], |r| r.get(0))?)
}
pub fn findings(db: &Connection) -> Result<Vec<Finding>> {
    if !has_findings(db)? {
        return Ok(vec![]);
    }
    let mut list = all(db, "SELECT id, claim, reading, sort, created, modified, created_by FROM findings ORDER BY sort, created", [], |r| {
        Ok(Finding { id: r.get(0)?, claim: r.get(1)?, reading: r.get(2)?, sort: r.get(3)?, created: r.get(4)?, modified: r.get(5)?, created_by: r.get(6)?, rests: vec![] })
    })?;
    let links: Vec<(String, Target)> = all(db, "SELECT finding_id, target_kind, target_id FROM finding_links ORDER BY id", [], |r| Ok((r.get(0)?, Target { kind: r.get(1)?, id: r.get(2)? })))?;
    for (id, t) in links {
        if let Some(f) = list.iter_mut().find(|f| f.id == id) {
            f.rests.push(t);
        }
    }
    Ok(list)
}
pub fn evidence(db: &Connection) -> Result<Vec<Evidence>> {
    if !has_findings(db)? {
        return Ok(vec![]);
    }
    all(db, "SELECT id, finding_id, selection_id, stance, note, words, created, created_by FROM evidence ORDER BY rowid", [], |r| {
        Ok(Evidence { id: r.get(0)?, finding_id: r.get(1)?, selection_id: r.get(2)?, stance: r.get(3)?, note: r.get(4)?, words: r.get(5)?, created: r.get(6)?, created_by: r.get(7)? })
    })
}
pub fn journal(db: &Connection) -> Result<Vec<Entry>> {
    if !has_findings(db)? {
        return Ok(vec![]);
    }
    let mut list = all(db, "SELECT seq, at, user, kind, what, was, now, reason, undone FROM journal ORDER BY seq", [], |r| {
        Ok(Entry { seq: r.get(0)?, at: r.get(1)?, user: r.get(2)?, kind: r.get(3)?, what: r.get(4)?, was: r.get(5)?, now: r.get(6)?, reason: r.get(7)?, undone: r.get(8)?, about: vec![] })
    })?;
    let about: Vec<(i64, String)> = all(db, "SELECT seq, target FROM journal_about", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let at: HashMap<i64, usize> = list.iter().enumerate().map(|(i, e)| (e.seq, i)).collect();
    for (seq, t) in about {
        if let Some(i) = at.get(&seq) {
            list[*i].about.push(t);
        }
    }
    Ok(list)
}
pub fn earlier(db: &Connection) -> Result<Vec<Earlier>> {
    if !has_findings(db)? {
        return Ok(vec![]);
    }
    all(db, "SELECT coding_id, at, user, was FROM coding_log ORDER BY id", [], |r| Ok(Earlier { coding_id: r.get(0)?, at: r.get(1)?, user: r.get(2)?, was: r.get(3)? }))
}

pub fn load(db: &Connection, with_text: bool) -> Result<Whole> {
    let sources = sources(db)?;
    let mut bodies = HashMap::new();
    for s in &sources {
        bodies.insert(s.id.clone(), body(db, &s.id, with_text)?);
    }
    Ok(Whole {
        project: project(db)?,
        users: users(db)?,
        bodies,
        sources,
        codes: codes(db)?,
        selections: selections(db, None)?,
        codings: codings(db, None)?,
        memos: memos(db)?,
        cases: cases(db)?,
        case_links: case_links(db)?,
        attributes: attributes(db)?,
        values: values(db)?,
        sets: sets(db)?,
        links: links(db)?,
        findings: findings(db)?,
        evidence: evidence(db)?,
        journal: journal(db)?,
        earlier: earlier(db)?,
        graphs: db.query_row("SELECT value FROM meta WHERE key = 'graphs'", [], |r| r.get(0)).optional()?,
    })
}

pub fn insert_source(db: &Connection, s: &Source, b: &SourceBody) -> Result<()> {
    db.prepare_cached("INSERT INTO sources(id, kind, name, description, file, original_name, created, modified, created_by, sort, width, height, duration_ms, pages) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?)")?
        .execute(params![s.id, s.kind, s.name, s.description, s.file, s.original_name, s.created, s.modified, s.created_by, s.sort, s.width, s.height, s.duration_ms, s.pages])?;
    insert_body(db, &s.id, b)
}
pub fn insert_body(db: &Connection, id: &str, b: &SourceBody) -> Result<()> {
    if let Some(t) = &b.text {
        db.execute("INSERT INTO source_text(source_id, text, words) VALUES(?,?,?)", params![id, t, super::words(t)])?;
    }
    for p in &b.pages {
        db.prepare_cached("INSERT INTO pages(source_id, page, start, end, w, h) VALUES(?,?,?,?,?,?)")?.execute(params![id, p.page, p.start, p.end, p.w, p.h])?;
    }
    for p in &b.sync {
        db.prepare_cached("INSERT INTO sync(id, source_id, pos, ms) VALUES(?,?,?,?)")?.execute(params![p.id, id, p.pos, p.ms])?;
    }
    for m in &b.marks {
        db.prepare_cached("INSERT INTO marks(source_id, start, end, kind) VALUES(?,?,?,?)")?.execute(params![id, m.start, m.end, m.kind])?;
    }
    Ok(())
}
pub fn insert_code(db: &Connection, c: &Code) -> Result<()> {
    db.prepare_cached("INSERT INTO codes(id, parent_id, sort, name, colour, definition, use_when, avoid_when, codable, key, created) VALUES(?,?,?,?,?,?,?,?,?,?,?)")?
        .execute(params![c.id, c.parent_id, c.sort, c.name, c.colour, c.definition, c.use_when, c.avoid_when, c.codable, c.key, c.created])?;
    Ok(())
}
pub fn insert_selection(db: &Connection, s: &Selection) -> Result<()> {
    db.prepare_cached("INSERT INTO selections(id, source_id, start, end, page, x1, y1, x2, y2, t1, t2, name, comment, created, created_by) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)")?
        .execute(params![s.id, s.source_id, s.start, s.end, s.page, s.x1, s.y1, s.x2, s.y2, s.t1, s.t2, s.name, s.comment, s.created, s.created_by])?;
    Ok(())
}
pub fn insert_coding(db: &Connection, c: &Coding) -> Result<()> {
    db.prepare_cached("INSERT INTO codings(id, selection_id, code_id, user_id, created, example) VALUES(?,?,?,?,?,?)")?
        .execute(params![c.id, c.selection_id, c.code_id, c.user_id, c.created, c.example])?;
    Ok(())
}
pub fn insert_memo(db: &Connection, m: &Memo) -> Result<()> {
    db.prepare_cached("INSERT INTO memos(id, title, body, created, modified, created_by) VALUES(?,?,?,?,?,?)")?
        .execute(params![m.id, m.title, m.body, m.created, m.modified, m.created_by])?;
    for t in &m.links {
        db.prepare_cached("INSERT OR IGNORE INTO memo_links(memo_id, target_kind, target_id) VALUES(?,?,?)")?.execute(params![m.id, t.kind, t.id])?;
    }
    Ok(())
}
pub fn insert_set(db: &Connection, s: &Set) -> Result<()> {
    db.execute("INSERT INTO sets(id, name, description, kind, sort) VALUES(?,?,?,?,?)", params![s.id, s.name, s.description, s.kind, s.sort])?;
    for t in &s.members {
        db.prepare_cached("INSERT OR IGNORE INTO set_members(set_id, member_kind, member_id) VALUES(?,?,?)")?.execute(params![s.id, t.kind, t.id])?;
    }
    Ok(())
}
pub fn insert_finding(db: &Connection, f: &Finding) -> Result<()> {
    db.execute("INSERT INTO findings(id, claim, reading, sort, created, modified, created_by) VALUES(?,?,?,?,?,?,?)", params![f.id, f.claim, f.reading, f.sort, f.created, f.modified, f.created_by])?;
    rest_on(db, f)
}
/// Replaces the codes and themes a finding rests on.
pub fn rest_on(db: &Connection, f: &Finding) -> Result<()> {
    for t in &f.rests {
        db.execute("INSERT INTO finding_links(finding_id, target_kind, target_id) VALUES(?,?,?) ON CONFLICT DO NOTHING", params![f.id, t.kind, t.id])?;
    }
    let old: Vec<(i64, String)> = all(db, "SELECT id, target_id FROM finding_links WHERE finding_id = ?", [&f.id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    for (id, _) in old.iter().filter(|o| !f.rests.iter().any(|t| t.id == o.1)) {
        db.execute("DELETE FROM finding_links WHERE id = ?", [id])?;
    }
    Ok(())
}
pub fn insert_evidence(db: &Connection, e: &Evidence) -> Result<()> {
    db.prepare_cached("INSERT INTO evidence(id, finding_id, selection_id, stance, note, words, created, created_by) VALUES(?,?,?,?,?,?,?,?)")?
        .execute(params![e.id, e.finding_id, e.selection_id, e.stance, e.note, e.words, e.created, e.created_by])?;
    Ok(())
}
pub fn insert_entry(db: &Connection, e: &Entry) -> Result<i64> {
    db.prepare_cached("INSERT INTO journal(at, user, kind, what, was, now, reason, undone) VALUES(?,?,?,?,?,?,?,?)")?.execute(params![e.at, e.user, e.kind, e.what, e.was, e.now, e.reason, e.undone])?;
    let seq = db.last_insert_rowid();
    for t in &e.about {
        db.prepare_cached("INSERT INTO journal_about(seq, target) VALUES(?,?) ON CONFLICT DO NOTHING")?.execute(params![seq, t])?;
    }
    Ok(seq)
}

pub fn insert_user(db: &Connection, u: &User) -> Result<()> {
    db.execute("INSERT INTO users(id, name, initials) VALUES(?,?,?)", params![u.id, u.name, u.initials])?;
    Ok(())
}
pub fn insert_case(db: &Connection, c: &Case) -> Result<()> {
    db.execute("INSERT INTO cases(id, name, description, sort) VALUES(?,?,?,?)", params![c.id, c.name, c.description, c.sort])?;
    Ok(())
}
pub fn insert_case_link(db: &Connection, l: &CaseLink) -> Result<()> {
    db.execute("INSERT INTO case_links(id, case_id, source_id, selection_id) VALUES(?,?,?,?)", params![l.id, l.case_id, l.source_id, l.selection_id])?;
    Ok(())
}
pub fn insert_attribute(db: &Connection, a: &Attribute) -> Result<()> {
    db.execute("INSERT INTO attributes(id, name, type, description, sort) VALUES(?,?,?,?,?)", params![a.id, a.name, a.kind, a.description, a.sort])?;
    Ok(())
}
pub fn set_value(db: &Connection, v: &Value) -> Result<()> {
    if v.value.is_empty() {
        db.execute("DELETE FROM attribute_values WHERE attribute_id = ? AND target_kind = ? AND target_id = ?", params![v.attribute_id, v.target_kind, v.target_id])?;
    } else {
        db.execute(
            "INSERT INTO attribute_values(attribute_id, target_kind, target_id, value) VALUES(?,?,?,?)
             ON CONFLICT(attribute_id, target_kind, target_id) DO UPDATE SET value = excluded.value",
            params![v.attribute_id, v.target_kind, v.target_id, v.value],
        )?;
    }
    Ok(())
}

pub fn insert_whole(db: &Connection, w: &Whole) -> Result<()> {
    db.execute_batch("PRAGMA defer_foreign_keys = ON")?;
    let p = &w.project;
    db.execute(
        "INSERT INTO project(one, id, name, description, created, modified, user_id, sample) VALUES(1,?,?,?,?,?,?,?)",
        params![p.id, p.name, p.description, p.created, p.modified, p.user_id, p.sample],
    )?;
    insert_content(db, w)?;
    for f in &w.findings {
        insert_finding(db, f)?;
    }
    for e in &w.evidence {
        insert_evidence(db, e)?;
    }
    for e in &w.journal {
        insert_entry(db, e)?;
    }
    for e in &w.earlier {
        db.prepare_cached("INSERT INTO coding_log(coding_id, at, user, was) VALUES(?,?,?,?)")?.execute(params![e.coding_id, e.at, e.user, e.was])?;
    }
    if let Some(g) = &w.graphs {
        db.execute("INSERT INTO meta(key, value) VALUES('graphs', ?)", [g])?;
    }
    Ok(())
}

/// Everything but the project row.
pub fn insert_content(db: &Connection, w: &Whole) -> Result<()> {
    let empty = SourceBody::default();
    for x in &w.users {
        insert_user(db, x)?;
    }
    for x in &w.sources {
        insert_source(db, x, w.bodies.get(&x.id).unwrap_or(&empty))?;
    }
    for x in &w.codes {
        insert_code(db, x)?;
    }
    for x in &w.selections {
        insert_selection(db, x)?;
    }
    for x in &w.codings {
        insert_coding(db, x)?;
    }
    for x in &w.memos {
        insert_memo(db, x)?;
    }
    for x in &w.cases {
        insert_case(db, x)?;
    }
    for x in &w.case_links {
        insert_case_link(db, x)?;
    }
    for x in &w.attributes {
        insert_attribute(db, x)?;
    }
    for x in &w.values {
        set_value(db, x)?;
    }
    for x in &w.sets {
        insert_set(db, x)?;
    }
    for x in &w.links {
        db.execute("INSERT INTO links(id, name, direction, colour, origin, target) VALUES(?,?,?,?,?,?)", params![x.id, x.name, x.direction, x.colour, x.origin, x.target])?;
    }
    Ok(())
}
