PRAGMA foreign_keys = ON;

-- Persist the selected remote sources for an import job in their own column so
-- they survive stage transitions and retries (diagnostics_json is overwritten
-- with progress/error messages as the pipeline runs).
ALTER TABLE import_jobs ADD COLUMN sources_json TEXT;

PRAGMA user_version = 4;
