CREATE TABLE project(
  one INTEGER PRIMARY KEY CHECK(one = 1), id TEXT NOT NULL, name TEXT NOT NULL, description TEXT NOT NULL DEFAULT '',
  created TEXT NOT NULL, modified TEXT NOT NULL, user_id TEXT NOT NULL DEFAULT '', sample INTEGER NOT NULL DEFAULT 0);
CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE users(id TEXT PRIMARY KEY, name TEXT NOT NULL, initials TEXT NOT NULL DEFAULT '');
CREATE TABLE sources(
  id TEXT PRIMARY KEY, kind TEXT NOT NULL, name TEXT NOT NULL, description TEXT NOT NULL DEFAULT '', file TEXT,
  original_name TEXT, created TEXT NOT NULL, modified TEXT NOT NULL, created_by TEXT, sort REAL NOT NULL DEFAULT 0,
  width INTEGER, height INTEGER, duration_ms INTEGER, pages INTEGER);
CREATE TABLE source_text(
  source_id TEXT PRIMARY KEY REFERENCES sources(id) ON DELETE CASCADE, text TEXT NOT NULL, rev INTEGER NOT NULL DEFAULT 1,
  words INTEGER NOT NULL DEFAULT 0);
CREATE TABLE pages(
  id INTEGER PRIMARY KEY, source_id TEXT NOT NULL REFERENCES sources(id) ON DELETE CASCADE, page INTEGER NOT NULL,
  start INTEGER NOT NULL, end INTEGER NOT NULL, w REAL NOT NULL, h REAL NOT NULL);
CREATE INDEX pages_source ON pages(source_id);
CREATE TABLE marks(
  id INTEGER PRIMARY KEY, source_id TEXT NOT NULL REFERENCES sources(id) ON DELETE CASCADE, start INTEGER NOT NULL,
  end INTEGER NOT NULL, kind TEXT NOT NULL);
CREATE INDEX marks_source ON marks(source_id);
CREATE TABLE sync(
  id TEXT PRIMARY KEY, source_id TEXT NOT NULL REFERENCES sources(id) ON DELETE CASCADE, pos INTEGER NOT NULL, ms INTEGER NOT NULL);
CREATE INDEX sync_source ON sync(source_id);
CREATE TABLE codes(
  id TEXT PRIMARY KEY, parent_id TEXT REFERENCES codes(id) ON DELETE CASCADE, sort REAL NOT NULL DEFAULT 0, name TEXT NOT NULL,
  colour TEXT NOT NULL, definition TEXT NOT NULL DEFAULT '', use_when TEXT NOT NULL DEFAULT '', avoid_when TEXT NOT NULL DEFAULT '',
  codable INTEGER NOT NULL DEFAULT 1, key TEXT, created TEXT NOT NULL);
CREATE INDEX codes_parent ON codes(parent_id);
CREATE TABLE selections(
  id TEXT PRIMARY KEY, source_id TEXT NOT NULL REFERENCES sources(id) ON DELETE CASCADE, start INTEGER, end INTEGER, page INTEGER,
  x1 REAL, y1 REAL, x2 REAL, y2 REAL, t1 INTEGER, t2 INTEGER, name TEXT NOT NULL DEFAULT '', comment TEXT NOT NULL DEFAULT '',
  created TEXT NOT NULL, created_by TEXT);
CREATE INDEX selections_source ON selections(source_id, start);
CREATE TABLE codings(
  id TEXT PRIMARY KEY, selection_id TEXT NOT NULL REFERENCES selections(id) ON DELETE CASCADE,
  code_id TEXT NOT NULL REFERENCES codes(id) ON DELETE CASCADE, user_id TEXT, created TEXT NOT NULL, example INTEGER NOT NULL DEFAULT 0);
CREATE INDEX codings_selection ON codings(selection_id);
CREATE INDEX codings_code ON codings(code_id);
CREATE TABLE memos(
  id TEXT PRIMARY KEY, title TEXT NOT NULL, body TEXT NOT NULL DEFAULT '', created TEXT NOT NULL, modified TEXT NOT NULL, created_by TEXT);
CREATE TABLE memo_links(
  id INTEGER PRIMARY KEY, memo_id TEXT NOT NULL REFERENCES memos(id) ON DELETE CASCADE, target_kind TEXT NOT NULL, target_id TEXT NOT NULL,
  UNIQUE(memo_id, target_kind, target_id));
CREATE INDEX memo_links_target ON memo_links(target_id);
CREATE TABLE cases(id TEXT PRIMARY KEY, name TEXT NOT NULL, description TEXT NOT NULL DEFAULT '', sort REAL NOT NULL DEFAULT 0);
CREATE TABLE case_links(
  id TEXT PRIMARY KEY, case_id TEXT NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
  source_id TEXT NOT NULL REFERENCES sources(id) ON DELETE CASCADE, selection_id TEXT REFERENCES selections(id) ON DELETE CASCADE);
CREATE INDEX case_links_case ON case_links(case_id);
CREATE TABLE attributes(
  id TEXT PRIMARY KEY, name TEXT NOT NULL, type TEXT NOT NULL, description TEXT NOT NULL DEFAULT '', sort REAL NOT NULL DEFAULT 0);
CREATE TABLE attribute_values(
  id INTEGER PRIMARY KEY, attribute_id TEXT NOT NULL REFERENCES attributes(id) ON DELETE CASCADE, target_kind TEXT NOT NULL,
  target_id TEXT NOT NULL, value TEXT NOT NULL, UNIQUE(attribute_id, target_kind, target_id));
CREATE TABLE sets(
  id TEXT PRIMARY KEY, name TEXT NOT NULL, description TEXT NOT NULL DEFAULT '', kind TEXT NOT NULL, sort REAL NOT NULL DEFAULT 0);
CREATE TABLE set_members(
  id INTEGER PRIMARY KEY, set_id TEXT NOT NULL REFERENCES sets(id) ON DELETE CASCADE, member_kind TEXT NOT NULL, member_id TEXT NOT NULL,
  UNIQUE(set_id, member_kind, member_id));
CREATE TABLE links(
  id TEXT PRIMARY KEY, name TEXT NOT NULL DEFAULT '', direction TEXT NOT NULL DEFAULT 'Associative', colour TEXT, origin TEXT NOT NULL,
  target TEXT NOT NULL);
-- Things that point at an item without a foreign key go with it.
CREATE TRIGGER code_gone AFTER DELETE ON codes BEGIN
  DELETE FROM set_members WHERE member_id = old.id; DELETE FROM memo_links WHERE target_id = old.id;
  DELETE FROM links WHERE origin = old.id OR target = old.id; END;
CREATE TRIGGER source_gone AFTER DELETE ON sources BEGIN
  DELETE FROM set_members WHERE member_id = old.id; DELETE FROM memo_links WHERE target_id = old.id;
  DELETE FROM attribute_values WHERE target_id = old.id; DELETE FROM links WHERE origin = old.id OR target = old.id; END;
CREATE TRIGGER case_gone AFTER DELETE ON cases BEGIN
  DELETE FROM attribute_values WHERE target_id = old.id; DELETE FROM memo_links WHERE target_id = old.id; END;
CREATE TRIGGER selection_gone AFTER DELETE ON selections BEGIN
  DELETE FROM memo_links WHERE target_id = old.id; DELETE FROM links WHERE origin = old.id OR target = old.id; END;
CREATE TRIGGER coding_gone AFTER DELETE ON codings BEGIN DELETE FROM memo_links WHERE target_id = old.id; END;
CREATE TRIGGER set_gone AFTER DELETE ON sets BEGIN DELETE FROM memo_links WHERE target_id = old.id; END;
CREATE TRIGGER memo_gone AFTER DELETE ON memos BEGIN
  DELETE FROM set_members WHERE member_id = old.id; DELETE FROM memo_links WHERE target_id = old.id; END;
