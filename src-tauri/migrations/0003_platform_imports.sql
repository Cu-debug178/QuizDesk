PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS platform_accounts (
  id TEXT PRIMARY KEY,
  provider TEXT NOT NULL CHECK (provider IN ('chaoxing')),
  display_name TEXT NOT NULL,
  username_hint TEXT,
  auth_method TEXT NOT NULL DEFAULT 'webview',
  status TEXT NOT NULL CHECK (status IN ('connected', 'expired', 'disconnected')) DEFAULT 'connected',
  last_authenticated_at TEXT,
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS remote_sources (
  id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL REFERENCES platform_accounts(id) ON DELETE CASCADE,
  provider TEXT NOT NULL CHECK (provider IN ('chaoxing')),
  remote_kind TEXT NOT NULL CHECK (remote_kind IN ('self_test', 'completed_assignment', 'published_exam')),
  course_id TEXT NOT NULL,
  class_id TEXT NOT NULL DEFAULT '',
  cpi TEXT NOT NULL DEFAULT '',
  activity_id TEXT NOT NULL DEFAULT '',
  title TEXT NOT NULL,
  remote_url_redacted TEXT NOT NULL DEFAULT '',
  metadata_json TEXT NOT NULL DEFAULT '{}',
  last_seen_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_remote_sources_identity
  ON remote_sources(account_id, provider, remote_kind, course_id, class_id, activity_id);

CREATE TABLE IF NOT EXISTS import_candidates (
  id TEXT PRIMARY KEY,
  import_job_id TEXT NOT NULL REFERENCES import_jobs(id) ON DELETE CASCADE,
  ordinal INTEGER NOT NULL,
  normalized_question_json TEXT NOT NULL,
  validation_json TEXT,
  decision TEXT NOT NULL CHECK (decision IN ('pending', 'accepted', 'rejected')) DEFAULT 'pending',
  duplicate_of_question_id TEXT REFERENCES questions(id) ON DELETE SET NULL,
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_import_candidates_job ON import_candidates(import_job_id);
CREATE UNIQUE INDEX IF NOT EXISTS idx_import_candidates_ordinal ON import_candidates(import_job_id, ordinal);

ALTER TABLE import_jobs ADD COLUMN profile_id TEXT;
ALTER TABLE import_jobs ADD COLUMN bank_id TEXT;
ALTER TABLE import_jobs ADD COLUMN provider TEXT;
ALTER TABLE import_jobs ADD COLUMN account_id TEXT REFERENCES platform_accounts(id) ON DELETE SET NULL;
ALTER TABLE import_jobs ADD COLUMN stage TEXT NOT NULL DEFAULT 'queued';
ALTER TABLE import_jobs ADD COLUMN retry_count INTEGER NOT NULL DEFAULT 0;
ALTER TABLE import_jobs ADD COLUMN diagnostics_json TEXT;
ALTER TABLE import_jobs ADD COLUMN cancel_requested INTEGER NOT NULL DEFAULT 0 CHECK (cancel_requested IN (0, 1));

PRAGMA user_version = 3;