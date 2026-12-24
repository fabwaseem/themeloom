// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Undo for everything. Temporary triggers note the opposite of every row change, so no
//! feature has to write its own undo and none can forget to.
use crate::error::Result;
use rusqlite::{Connection, params};
use serde::Serialize;

const TABLES: [&str; 18] = [
    "project", "meta", "users", "sources", "source_text", "pages", "marks", "sync", "codes", "selections", "codings", "memos",
    "memo_links", "cases", "case_links", "attributes", "attribute_values", "sets",
];
const MORE: [&str; 6] = ["set_members", "links", "findings", "finding_links", "evidence", "coding_log"];
/// Older steps are forgotten first.
const KEEP: usize = 300;

#[derive(Default)]
pub struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
    next: i64,
}

struct Step {
    group: i64,
    label: String,
    /// The entry in the journal that this step wrote.
    entry: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct HistoryState {
    pub undo: Option<String>,
    pub redo: Option<String>,
}

/// Creates the log and its triggers for this connection.
pub fn install(db: &Connection) -> Result<()> {
    let mut sql = String::from(
        "CREATE TEMP TABLE undo_log(seq INTEGER PRIMARY KEY, grp INTEGER NOT NULL, sql TEXT NOT NULL);
         CREATE INDEX temp.undo_grp ON undo_log(grp);
         CREATE TEMP TABLE undo_now(one INTEGER PRIMARY KEY, grp INTEGER NOT NULL, back INTEGER NOT NULL DEFAULT 0);
         INSERT INTO undo_now VALUES(1, 0, 0);",
    );
    for t in TABLES.iter().chain(&MORE) {
        let cols: Vec<String> = db
            .prepare(&format!("SELECT name FROM pragma_table_info('{t}')"))?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let set = cols.iter().map(|c| format!("\"{c}\"='||quote(old.\"{c}\")||'")).collect::<Vec<_>>().join(",");
        let names = cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(",");
        let values = cols.iter().map(|c| format!("'||quote(old.\"{c}\")||'")).collect::<Vec<_>>().join(",");
        let changed = cols.iter().map(|c| format!("old.\"{c}\" IS NOT new.\"{c}\"")).collect::<Vec<_>>().join(" OR ");
        let log = "INSERT INTO undo_log(grp, sql) SELECT grp,";
        let on = "FROM undo_now WHERE grp > 0;";
        sql.push_str(&format!(
            "CREATE TEMP TRIGGER undo_i_{t} AFTER INSERT ON main.{t} BEGIN {log} 'DELETE FROM {t} WHERE rowid='||new.rowid {on} END;
             CREATE TEMP TRIGGER undo_u_{t} AFTER UPDATE ON main.{t} WHEN {changed} BEGIN {log} 'UPDATE {t} SET {set} WHERE rowid='||old.rowid {on} END;
             CREATE TEMP TRIGGER undo_d_{t} BEFORE DELETE ON main.{t} BEGIN {log} 'INSERT OR IGNORE INTO {t}(rowid,{names}) VALUES('||old.rowid||',{values})' {on} END;"
        ));
    }
    // Undo puts the old code back and removes the note about it, so it must not add one.
    sql.push_str(
        "CREATE TEMP TRIGGER coding_moved AFTER UPDATE OF code_id ON main.codings
         WHEN old.code_id IS NOT new.code_id AND (SELECT back FROM undo_now) = 0 BEGIN
           INSERT INTO coding_log(coding_id, at, user, was) SELECT old.id, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
             COALESCE((SELECT u.name FROM users u JOIN project p ON p.user_id = u.id), ''), name FROM codes WHERE id = old.code_id; END;",
    );
    db.execute_batch(&sql)?;
    Ok(())
}

impl History {
    pub fn state(&self) -> HistoryState {
        HistoryState { undo: self.undo.last().map(|s| s.label.clone()), redo: self.redo.last().map(|s| s.label.clone()) }
    }

    fn begin(&mut self, db: &Connection) -> Result<i64> {
        self.next += 1;
        db.execute("UPDATE undo_now SET grp = ?", [self.next])?;
        Ok(self.next)
    }

    fn forget(db: &Connection, step: &Step) -> Result<()> {
        db.execute("DELETE FROM undo_log WHERE grp = ?", [step.group])?;
        Ok(())
    }

    /// Runs `f` as one undoable step. Nothing is kept when it fails.
    pub fn step<T>(&mut self, db: &mut Connection, label: &str, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let tx = db.transaction()?;
        let group = self.begin(&tx)?;
        let out = f(&tx)?;
        let wrote: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM undo_log WHERE grp = ?)", [group], |r| r.get(0))?;
        tx.execute("UPDATE undo_now SET grp = 0", [])?;
        if wrote {
            tx.execute("UPDATE project SET modified = ?", [crate::core::model::now()])?;
            for s in self.redo.drain(..) {
                Self::forget(&tx, &s)?;
            }
            self.undo.push(Step { group, label: label.to_string(), entry: None });
            if self.undo.len() > KEEP {
                Self::forget(&tx, &self.undo.remove(0))?;
            }
        }
        tx.commit()?;
        Ok(out)
    }

    /// Ties the last step to its entry in the journal, so undo can mark it.
    pub fn tie(&mut self, entry: i64) {
        if let Some(s) = self.undo.last_mut() {
            s.entry = Some(entry);
        }
    }

    pub fn undo(&mut self, db: &mut Connection) -> Result<Option<String>> {
        self.travel(db, true)
    }
    pub fn redo(&mut self, db: &mut Connection) -> Result<Option<String>> {
        self.travel(db, false)
    }

    fn travel(&mut self, db: &mut Connection, back: bool) -> Result<Option<String>> {
        let Some(step) = (if back { self.undo.last() } else { self.redo.last() }).map(|s| (s.group, s.label.clone(), s.entry)) else {
            return Ok(None);
        };
        let tx = db.transaction()?;
        // Parents and children may come back in any order.
        tx.execute_batch("PRAGMA defer_foreign_keys = ON")?;
        self.next += 1;
        tx.execute("UPDATE undo_now SET grp = ?, back = 1", [self.next])?;
        let group = self.next;
        let list: Vec<String> = tx
            .prepare("SELECT sql FROM undo_log WHERE grp = ? ORDER BY seq DESC")?
            .query_map([step.0], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for sql in list {
            tx.execute(&sql, [])?;
        }
        tx.execute("UPDATE undo_now SET grp = 0, back = 0", [])?;
        if let Some(seq) = step.2 {
            tx.execute("UPDATE journal SET undone = ? WHERE seq = ?", params![back, seq])?;
        }
        tx.execute("DELETE FROM undo_log WHERE grp = ?", params![step.0])?;
        tx.commit()?;
        let moved = Step { group, label: step.1.clone(), entry: step.2 };
        if back {
            self.undo.pop();
            self.redo.push(moved);
        } else {
            self.redo.pop();
            self.undo.push(moved);
        }
        Ok(Some(step.1))
    }
}
