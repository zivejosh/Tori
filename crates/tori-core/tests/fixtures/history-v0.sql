CREATE TABLE IF NOT EXISTS runs (
  id INTEGER PRIMARY KEY,
  preset TEXT NOT NULL,
  started_at INTEGER NOT NULL,
  state TEXT NOT NULL,
  undoes INTEGER REFERENCES runs(id)
);
CREATE TABLE IF NOT EXISTS moves (
  id INTEGER PRIMARY KEY,
  run INTEGER NOT NULL REFERENCES runs(id),
  src TEXT NOT NULL,
  dst TEXT NOT NULL,
  base TEXT NOT NULL,
  is_dir INTEGER NOT NULL,
  size INTEGER NOT NULL,
  mtime_ns INTEGER NOT NULL,
  file_id INTEGER NOT NULL,
  kind TEXT NOT NULL,
  reason TEXT NOT NULL,
  from_label TEXT NOT NULL,
  to_label TEXT NOT NULL,
  undoes INTEGER REFERENCES moves(id),
  status TEXT NOT NULL,
  problem TEXT
);
CREATE INDEX IF NOT EXISTS moves_by_run ON moves(run, status);
CREATE INDEX IF NOT EXISTS moves_pending ON moves(status) WHERE status = 'pending';
CREATE TABLE IF NOT EXISTS skips (
  run INTEGER NOT NULL REFERENCES runs(id),
  path TEXT NOT NULL,
  reason TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS skips_by_run ON skips(run);
CREATE TABLE IF NOT EXISTS settings (name TEXT PRIMARY KEY, value TEXT NOT NULL);
INSERT INTO runs VALUES (1, 'simple-by-type', 1766700000, 'finished', NULL);
INSERT INTO moves VALUES (1, 1, '/files/Resume.pdf', '/files/Documents/Resume (2).pdf', '/files', 0, 10, 1732000000000000000, 1234, '"document"', '{"code":"type","kind":"document","ext":"pdf"}', 'files', 'files/Documents', NULL, 'done', NULL);
INSERT INTO moves VALUES (2, 1, '/files/日本語.pdf', '/files/Documents/日本語.pdf', '/files', 0, 10, 1732000000000000000, 1235, '"document"', '{"code":"type","kind":"document","ext":"pdf"}', 'files', 'files/Documents', NULL, 'done', NULL);
INSERT INTO skips VALUES (1, '/files/.hidden', '{"code":"hidden"}');
INSERT INTO settings VALUES ('theme', 'kept');
