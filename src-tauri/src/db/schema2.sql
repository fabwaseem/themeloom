-- Version 2: findings with their evidence, and a record of the decisions behind them.
CREATE TABLE findings(
  id TEXT PRIMARY KEY, claim TEXT NOT NULL, reading TEXT NOT NULL DEFAULT '', sort REAL NOT NULL DEFAULT 0, created TEXT NOT NULL,
  modified TEXT NOT NULL, created_by TEXT);
CREATE TABLE finding_links(
  id INTEGER PRIMARY KEY, finding_id TEXT NOT NULL REFERENCES findings(id) ON DELETE CASCADE, target_kind TEXT NOT NULL,
  target_id TEXT NOT NULL, UNIQUE(finding_id, target_kind, target_id));
CREATE TABLE evidence(
  id TEXT PRIMARY KEY, finding_id TEXT NOT NULL REFERENCES findings(id) ON DELETE CASCADE,
  selection_id TEXT NOT NULL REFERENCES selections(id) ON DELETE CASCADE, stance TEXT NOT NULL, note TEXT NOT NULL DEFAULT '',
  words TEXT NOT NULL DEFAULT '', created TEXT NOT NULL, created_by TEXT, UNIQUE(finding_id, selection_id));
CREATE INDEX evidence_selection ON evidence(selection_id);
-- What was decided, by whom and when. Undone steps stay and are marked.
CREATE TABLE journal(
  seq INTEGER PRIMARY KEY, at TEXT NOT NULL, user TEXT NOT NULL DEFAULT '', kind TEXT NOT NULL, what TEXT NOT NULL,
  was TEXT NOT NULL DEFAULT '', now TEXT NOT NULL DEFAULT '', reason TEXT NOT NULL DEFAULT '', undone INTEGER NOT NULL DEFAULT 0);
CREATE TABLE journal_about(seq INTEGER NOT NULL REFERENCES journal(seq) ON DELETE CASCADE, target TEXT NOT NULL, PRIMARY KEY(seq, target)) WITHOUT ROWID;
-- The names a coding had before a merge, a split or a recoding.
CREATE TABLE coding_log(
  id INTEGER PRIMARY KEY, coding_id TEXT NOT NULL REFERENCES codings(id) ON DELETE CASCADE, at TEXT NOT NULL,
  user TEXT NOT NULL DEFAULT '', was TEXT NOT NULL);
CREATE INDEX coding_log_coding ON coding_log(coding_id);
CREATE TRIGGER code_gone_2 AFTER DELETE ON codes BEGIN DELETE FROM finding_links WHERE target_id = old.id; END;
CREATE TRIGGER set_gone_2 AFTER DELETE ON sets BEGIN DELETE FROM finding_links WHERE target_id = old.id; END;
