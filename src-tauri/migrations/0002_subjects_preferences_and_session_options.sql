PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS subjects (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  accent TEXT NOT NULL DEFAULT '#19764d',
  sort_order INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  archived_at TEXT
);

INSERT OR IGNORE INTO subjects(id, name, description, accent, sort_order)
VALUES ('subject-java', 'Java', 'Java 相关题库', '#19764d', 0);

ALTER TABLE question_banks ADD COLUMN subject_id TEXT REFERENCES subjects(id) ON DELETE RESTRICT;
UPDATE question_banks SET subject_id = 'subject-java' WHERE subject_id IS NULL;

CREATE TABLE IF NOT EXISTS profile_preferences (
  profile_id TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  key TEXT NOT NULL,
  value_json TEXT NOT NULL,
  updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  PRIMARY KEY(profile_id, key)
);

ALTER TABLE quiz_sessions ADD COLUMN current_position INTEGER NOT NULL DEFAULT 0;
ALTER TABLE session_questions ADD COLUMN option_order_json TEXT NOT NULL DEFAULT '[]';

UPDATE quiz_sessions AS old
SET status = 'abandoned'
WHERE old.status = 'active'
  AND EXISTS (
    SELECT 1 FROM quiz_sessions AS newer
    WHERE newer.profile_id = old.profile_id
      AND newer.status = 'active'
      AND (
        newer.started_at > old.started_at OR
        (newer.started_at = old.started_at AND newer.id > old.id)
      )
  );

CREATE UNIQUE INDEX IF NOT EXISTS idx_quiz_sessions_one_active_profile
  ON quiz_sessions(profile_id) WHERE status = 'active';

PRAGMA user_version = 2;
