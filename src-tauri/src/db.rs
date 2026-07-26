use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{BufReader, Read},
    path::Path,
};

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde_json::json;
use sha2::{Digest, Sha256};
use thiserror::Error;
use uuid::Uuid;

use crate::models::*;
use crate::platforms::{RemoteQuestion, RemoteSnapshot};

const MIGRATION_0001: &str = include_str!("../migrations/0001_initial.sql");
const MIGRATION_0002: &str =
    include_str!("../migrations/0002_subjects_preferences_and_session_options.sql");
const MIGRATION_0003: &str = include_str!("../migrations/0003_platform_imports.sql");
const MIGRATION_0004: &str = include_str!("../migrations/0004_import_job_sources.sql");
const LEGACY_SEED: &str = include_str!("../resources/legacy-question-bank.json");
const UUID_NAMESPACE: Uuid = Uuid::from_u128(0x7db568c6_4a78_4b83_aee5_d616c58a57d8);
const PREFERENCES_KEY: &str = "quizdesk.preferences.v1";

#[derive(Debug, Error)]
pub enum AppError {
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("invalid bundled seed: {0}")]
    Seed(#[from] serde_json::Error),
    #[error("file operation failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Validation(String),
}

pub type AppResult<T> = Result<T, AppError>;

pub struct Database {
    connection: Connection,
}

impl Database {
    pub fn open(path: &Path, resource_dir: Option<&Path>, data_dir: &Path) -> AppResult<Self> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let connection = Connection::open(path)?;
        let mut database = Self { connection };
        database.configure()?;
        database.migrate()?;
        database.seed(resource_dir, data_dir)?;
        Ok(database)
    }

    #[cfg(test)]
    pub fn in_memory() -> AppResult<Self> {
        let connection = Connection::open_in_memory()?;
        let mut database = Self { connection };
        database.configure()?;
        database.migrate()?;
        database.seed(None, Path::new("seed-data"))?;
        Ok(database)
    }

    fn configure(&self) -> AppResult<()> {
        self.connection.execute_batch(
            "PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL; PRAGMA busy_timeout = 5000;",
        )?;
        Ok(())
    }

    fn migrate(&self) -> AppResult<()> {
        let version: i64 = self
            .connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version < 1 {
            self.apply_migration(MIGRATION_0001)?;
        }
        if version < 2 {
            self.apply_migration(MIGRATION_0002)?;
        }
        if version < 3 {
            self.apply_migration(MIGRATION_0003)?;
        }
        if version < 4 {
            self.apply_migration(MIGRATION_0004)?;
        }
        Ok(())
    }

    fn apply_migration(&self, sql: &str) -> AppResult<()> {
        let migration = format!("BEGIN IMMEDIATE;\n{sql}\nCOMMIT;");
        if let Err(error) = self.connection.execute_batch(&migration) {
            let _ = self.connection.execute_batch("ROLLBACK;");
            return Err(error.into());
        }
        Ok(())
    }

    fn seed(&mut self, resource_dir: Option<&Path>, data_dir: &Path) -> AppResult<()> {
        let seed: LegacySeed = serde_json::from_str(LEGACY_SEED)?;
        if seed.schema_version != 1
            || seed.audit.total != 374
            || seed.audit.unique_ids != 374
            || seed.audit.source_files != 11
            || seed.audit.duplicate_groups != 24
        {
            return Err(AppError::Validation("legacy seed audit failed".into()));
        }
        let storage_paths = prepare_source_files(&seed, resource_dir, data_dir)?;
        let already_seeded: bool = self.connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM app_metadata WHERE key = 'legacy_seed_v1')",
            [],
            |row| row.get(0),
        )?;
        if already_seeded {
            let question_count: i64 =
                self.connection
                    .query_row("SELECT COUNT(*) FROM questions", [], |row| row.get(0))?;
            let source_count: i64 =
                self.connection
                    .query_row("SELECT COUNT(*) FROM source_files", [], |row| row.get(0))?;
            if question_count != seed.audit.total as i64
                || source_count != seed.audit.source_files as i64
            {
                return Err(AppError::Validation(format!(
                    "seeded database audit failed: expected {}/{} questions/sources, found {question_count}/{source_count}",
                    seed.audit.total, seed.audit.source_files
                )));
            }
            for source in &seed.sources {
                self.connection.execute(
                    "UPDATE source_files SET storage_path = ?1 WHERE id = ?2",
                    params![storage_paths[&source.id], source.id],
                )?;
            }
            return Ok(());
        }
        let transaction = self.connection.transaction()?;
        insert_seed(&transaction, &seed, &storage_paths)?;
        transaction.commit()?;
        Ok(())
    }

    pub fn bootstrap(&self) -> AppResult<BootstrapDto> {
        let profiles = self.list_profiles()?;
        let active_profile_id = profiles
            .iter()
            .find(|profile| profile.is_active)
            .map(|profile| profile.id.clone())
            .ok_or_else(|| AppError::Validation("no active profile".into()))?;
        let subjects = self.list_subjects()?;
        let banks = self.list_banks()?;
        let sources = self.list_sources()?;
        let questions = self.list_questions(&active_profile_id)?;
        let preferences = self.load_preferences(&active_profile_id)?;
        let active_session = self.active_session(&active_profile_id)?;
        let stats = self.profile_stats(&active_profile_id)?;
        let source_file_count =
            self.connection
                .query_row("SELECT COUNT(*) FROM source_files", [], |row| row.get(0))?;
        let duplicate_group_count = self.connection.query_row(
            "SELECT COUNT(*) FROM (SELECT duplicate_fingerprint FROM questions GROUP BY duplicate_fingerprint HAVING COUNT(*) > 1)",
            [],
            |row| row.get(0),
        )?;
        Ok(BootstrapDto {
            profiles,
            active_profile_id,
            subjects,
            banks,
            sources,
            questions,
            preferences,
            active_session,
            stats,
            source_file_count,
            duplicate_group_count,
        })
    }

    pub fn create_profile(&mut self, name: &str) -> AppResult<ProfileDto> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 40 {
            return Err(AppError::Validation("档案名称需为 1-40 个字符".into()));
        }
        let duplicate: bool = self.connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM profiles WHERE lower(name) = lower(?1) AND archived_at IS NULL)",
            [name],
            |row| row.get(0),
        )?;
        if duplicate {
            return Err(AppError::Validation("已存在同名学习档案".into()));
        }
        let id = Uuid::new_v4().to_string();
        let tx = self.connection.transaction()?;
        tx.execute(
            "UPDATE profiles SET is_active = 0, updated_at = CURRENT_TIMESTAMP",
            [],
        )?;
        tx.execute(
            "INSERT INTO profiles(id, name, is_active) VALUES (?1, ?2, 1)",
            params![id, name],
        )?;
        tx.commit()?;
        Ok(ProfileDto {
            id,
            name: name.to_owned(),
            is_active: true,
        })
    }

    pub fn activate_profile(&mut self, profile_id: &str) -> AppResult<()> {
        let tx = self.connection.transaction()?;
        let exists: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM profiles WHERE id = ?1 AND archived_at IS NULL)",
            [profile_id],
            |row| row.get(0),
        )?;
        if !exists {
            return Err(AppError::Validation("档案不存在".into()));
        }
        tx.execute("UPDATE profiles SET is_active = 0", [])?;
        tx.execute(
            "UPDATE profiles SET is_active = 1, updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
            [profile_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    fn list_profiles(&self) -> AppResult<Vec<ProfileDto>> {
        let mut statement = self.connection.prepare(
            "SELECT id, name, is_active FROM profiles WHERE archived_at IS NULL ORDER BY is_active DESC, created_at",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(ProfileDto {
                id: row.get(0)?,
                name: row.get(1)?,
                is_active: row.get::<_, i64>(2)? == 1,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    fn list_subjects(&self) -> AppResult<Vec<SubjectDto>> {
        let mut statement = self.connection.prepare(
            "SELECT s.id, s.name, s.description, s.accent, s.sort_order,
                    COUNT(DISTINCT q.id), COUNT(DISTINCT qo.source_file_id), COUNT(DISTINCT b.id)
             FROM subjects s
             LEFT JOIN question_banks b ON b.subject_id = s.id AND b.archived_at IS NULL
             LEFT JOIN questions q ON q.bank_id = b.id AND q.archived_at IS NULL
             LEFT JOIN question_origins qo ON qo.question_id = q.id
             WHERE s.archived_at IS NULL
             GROUP BY s.id
             ORDER BY s.sort_order, s.created_at, s.id",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(SubjectDto {
                id: row.get(0)?,
                name: row.get(1)?,
                description: row.get(2)?,
                accent: row.get(3)?,
                sort_order: row.get(4)?,
                question_count: row.get(5)?,
                source_count: row.get(6)?,
                bank_count: row.get(7)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    fn list_sources(&self) -> AppResult<Vec<SourceSummaryDto>> {
        let mut statement = self.connection.prepare(
            "SELECT sf.id, sf.original_name, sf.source_type, COUNT(DISTINCT qo.question_id)
             FROM source_files sf
             LEFT JOIN question_origins qo ON qo.source_file_id = sf.id
             GROUP BY sf.id
             ORDER BY sf.created_at, sf.original_name, sf.id",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(SourceSummaryDto {
                id: row.get(0)?,
                original_name: row.get(1)?,
                source_type: row.get(2)?,
                question_count: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    fn list_banks(&self) -> AppResult<Vec<BankDto>> {
        let mut statement = self.connection.prepare(
            "SELECT b.id, b.subject_id, b.name, b.description, COUNT(DISTINCT q.id)
             FROM question_banks b
             LEFT JOIN questions q ON q.bank_id = b.id AND q.archived_at IS NULL
             WHERE b.archived_at IS NULL
             GROUP BY b.id
             ORDER BY b.created_at, b.id",
        )?;
        let mut rows = statement.query([])?;
        let mut banks = Vec::new();
        while let Some(row) = rows.next()? {
            let id: String = row.get(0)?;
            let subject_id: Option<String> = row.get(1)?;
            banks.push(BankDto {
                subject_id: subject_id.ok_or_else(|| {
                    AppError::Validation(format!("question bank {id} has no subject_id assignment"))
                })?,
                id,
                name: row.get(2)?,
                description: row.get(3)?,
                question_count: row.get(4)?,
            });
        }
        Ok(banks)
    }

    pub fn list_questions(&self, profile_id: &str) -> AppResult<Vec<QuestionDto>> {
        let mut source_file_ids_by_question = HashMap::<String, Vec<String>>::new();
        {
            let mut origin_statement = self.connection.prepare(
                "SELECT DISTINCT question_id, source_file_id
                 FROM question_origins
                 ORDER BY question_id, source_file_id",
            )?;
            let origins = origin_statement.query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?;
            for origin in origins {
                let (question_id, source_file_id) = origin?;
                source_file_ids_by_question
                    .entry(question_id)
                    .or_default()
                    .push(source_file_id);
            }
        }

        let mut statement = self.connection.prepare(
            "SELECT q.id, q.legacy_id, q.bank_id, q.source_label, sf.source_type,
                    qo.original_number, q.question_type, q.score, q.stem,
                    json_extract(q.answer_data, '$.raw'), q.answer_status,
                    q.source_submitted_answer, q.explanation,
                    COALESCE(p.attempts_count, 0), COALESCE(p.correct_count, 0),
                    COALESCE(p.wrong_count, 0), COALESCE(p.consecutive_correct, 0),
                    COALESCE(p.status, 'new'), p.last_reviewed_at
             FROM questions q
             JOIN question_origins qo ON qo.id = (
                 SELECT candidate.id
                 FROM question_origins candidate
                 WHERE candidate.question_id = q.id
                 ORDER BY candidate.source_file_id,
                          candidate.original_number IS NULL,
                          candidate.original_number,
                          candidate.id
                 LIMIT 1
             )
             JOIN source_files sf ON sf.id = qo.source_file_id
             LEFT JOIN question_progress p
               ON p.question_id = q.id AND p.profile_id = ?1
             WHERE q.archived_at IS NULL
             ORDER BY q.source_label, qo.original_number, q.id",
        )?;
        let mut rows = statement.query([profile_id])?;
        let mut questions = Vec::new();
        while let Some(row) = rows.next()? {
            let question_id: String = row.get(0)?;
            let source_file_ids = source_file_ids_by_question
                .remove(&question_id)
                .ok_or_else(|| {
                    AppError::Validation(format!(
                        "question {question_id} has no source file origin"
                    ))
                })?;
            let question_type: String = row.get(6)?;
            let mut option_statement = self.connection.prepare(
                "SELECT option_key, content FROM question_options WHERE question_id = ?1 ORDER BY position",
            )?;
            let options = option_statement
                .query_map([&question_id], |option| {
                    Ok(QuestionOptionDto {
                        key: option.get(0)?,
                        content: option.get(1)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            questions.push(QuestionDto {
                id: question_id,
                legacy_id: row.get(1)?,
                bank_id: row.get(2)?,
                source: row.get(3)?,
                source_type: row.get(4)?,
                source_file_ids,
                original_number: row.get(5)?,
                type_label: type_label(&question_type).to_owned(),
                question_type,
                score: row.get(7)?,
                stem: row.get(8)?,
                options,
                answer: row.get(9)?,
                answer_status: row.get(10)?,
                student_answer: row.get(11)?,
                analysis: row.get(12)?,
                progress: ProgressDto {
                    attempts: row.get(13)?,
                    correct: row.get(14)?,
                    wrong: row.get(15)?,
                    consecutive_correct: row.get(16)?,
                    status: row.get(17)?,
                    last_reviewed_at: row.get(18)?,
                },
            });
        }
        Ok(questions)
    }

    pub fn load_preferences(&self, profile_id: &str) -> AppResult<ProfilePreferencesDto> {
        let raw: Option<String> = self
            .connection
            .query_row(
                "SELECT value_json FROM profile_preferences WHERE profile_id = ?1 AND key = ?2",
                params![profile_id, PREFERENCES_KEY],
                |row| row.get(0),
            )
            .optional()?;
        let Some(raw) = raw else {
            return Ok(ProfilePreferencesDto::default());
        };
        let Ok(preferences) = serde_json::from_str::<ProfilePreferencesDto>(&raw) else {
            return Ok(ProfilePreferencesDto::default());
        };
        Ok(validate_preferences(preferences).unwrap_or_default())
    }

    pub fn save_preferences(
        &mut self,
        input: SavePreferencesInput,
    ) -> AppResult<ProfilePreferencesDto> {
        let preferences = validate_preferences(input.preferences)?;
        let value = serde_json::to_string(&preferences)?;
        self.connection.execute(
            "INSERT INTO profile_preferences(profile_id, key, value_json, updated_at)
             VALUES (?1, ?2, ?3, CURRENT_TIMESTAMP)
             ON CONFLICT(profile_id, key) DO UPDATE SET
               value_json = excluded.value_json,
               updated_at = CURRENT_TIMESTAMP",
            params![input.profile_id, PREFERENCES_KEY, value],
        )?;
        Ok(preferences)
    }

    pub fn active_session(&self, profile_id: &str) -> AppResult<Option<ActiveSessionDto>> {
        let session: Option<(String, String, String, i64)> = self
            .connection
            .query_row(
                "SELECT id, bank_id, mode, current_position
                 FROM quiz_sessions
                 WHERE profile_id = ?1 AND status = 'active'
                 ORDER BY started_at DESC, id DESC
                 LIMIT 1",
                [profile_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()?;
        let Some((id, bank_id, mode, current_position)) = session else {
            return Ok(None);
        };
        let mut statement = self.connection.prepare(
            "SELECT question_id, option_order_json
             FROM session_questions WHERE session_id = ?1 ORDER BY position",
        )?;
        let rows = statement.query_map([&id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut questions = Vec::new();
        for row in rows {
            let (question_id, raw_order) = row?;
            let mut option_order = serde_json::from_str::<Vec<String>>(&raw_order)?;
            if option_order.is_empty() {
                let mut option_statement = self.connection.prepare(
                    "SELECT option_key FROM question_options WHERE question_id = ?1 ORDER BY position",
                )?;
                option_order = option_statement
                    .query_map([&question_id], |option| option.get(0))?
                    .collect::<Result<Vec<_>, _>>()?;
            }
            validate_option_order(&self.connection, &question_id, &option_order)?;
            questions.push(SessionQuestionDto {
                question_id,
                option_order,
            });
        }
        Ok(Some(ActiveSessionDto {
            id,
            bank_id,
            mode,
            current_position,
            questions,
        }))
    }

    fn profile_stats(&self, profile_id: &str) -> AppResult<ProfileStatsDto> {
        let (attempts, correct, wrong): (i64, i64, i64) = self.connection.query_row(
            "SELECT COUNT(*),
                    COALESCE(SUM(CASE WHEN is_correct = 1 THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN is_correct = 0 THEN 1 ELSE 0 END), 0)
             FROM attempts
             WHERE profile_id = ?1",
            [profile_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        let (mastered, weak, mistakes, due_reviews): (i64, i64, i64, i64) = self
            .connection
            .query_row(
                "SELECT
                   COALESCE(SUM(CASE WHEN status = 'mastered' THEN 1 ELSE 0 END), 0),
                   COALESCE(SUM(CASE WHEN status = 'weak' THEN 1 ELSE 0 END), 0),
                   COALESCE(SUM(CASE WHEN status = 'mistake' THEN 1 ELSE 0 END), 0),
                   COALESCE(SUM(CASE WHEN next_review_at IS NOT NULL AND next_review_at <= CURRENT_TIMESTAMP THEN 1 ELSE 0 END), 0)
                 FROM question_progress
                 WHERE profile_id = ?1",
                [profile_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )?;
        let graded = correct + wrong;
        Ok(ProfileStatsDto {
            attempts,
            correct,
            wrong,
            accuracy: (graded > 0)
                .then(|| ((correct as f64 * 100.0) / graded as f64).round() as i64),
            mastered,
            weak,
            mistakes,
            due_reviews,
        })
    }

    pub fn start_session(&mut self, input: StartSessionInput) -> AppResult<SessionDto> {
        if input.questions.is_empty() {
            return Err(AppError::Validation("场次至少需要一道题".into()));
        }
        if !matches!(input.mode.as_str(), "quiz" | "study" | "mistakes") {
            return Err(AppError::Validation("刷题模式无效".into()));
        }
        let session_id = Uuid::new_v4().to_string();
        let tx = self.connection.transaction()?;
        let has_active: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM quiz_sessions WHERE profile_id = ?1 AND status = 'active')",
            [&input.profile_id],
            |row| row.get(0),
        )?;
        if has_active && !input.replace_active {
            return Err(AppError::Validation("当前档案存在未完成场次".into()));
        }
        if has_active {
            tx.execute(
                "UPDATE quiz_sessions SET status = 'abandoned', completed_at = CURRENT_TIMESTAMP WHERE profile_id = ?1 AND status = 'active'",
                [&input.profile_id],
            )?;
        }
        let mut seen_questions = HashSet::new();
        for question in &input.questions {
            if !seen_questions.insert(question.question_id.as_str()) {
                return Err(AppError::Validation("同一场次不能重复包含题目".into()));
            }
            let belongs_to_bank: bool = tx.query_row(
                "SELECT EXISTS(
                   SELECT 1 FROM questions
                   WHERE id = ?1 AND bank_id = ?2 AND archived_at IS NULL
                 )",
                params![question.question_id, input.bank_id],
                |row| row.get(0),
            )?;
            if !belongs_to_bank {
                return Err(AppError::Validation(format!(
                    "题目 {} 不属于当前题库",
                    question.question_id
                )));
            }
            validate_option_order(&tx, &question.question_id, &question.option_order)?;
        }
        tx.execute(
            "INSERT INTO quiz_sessions(id, profile_id, bank_id, mode) VALUES (?1, ?2, ?3, ?4)",
            params![session_id, input.profile_id, input.bank_id, input.mode],
        )?;
        for (position, question) in input.questions.iter().enumerate() {
            let option_order_json = serde_json::to_string(&question.option_order)?;
            tx.execute(
                "INSERT INTO session_questions(session_id, question_id, position, option_order_json)
                 VALUES (?1, ?2, ?3, ?4)",
                params![
                    session_id,
                    question.question_id,
                    position as i64,
                    option_order_json
                ],
            )?;
        }
        tx.commit()?;
        Ok(SessionDto {
            id: session_id,
            question_count: input.questions.len(),
        })
    }

    pub fn set_session_position(
        &mut self,
        session_id: &str,
        profile_id: &str,
        position: i64,
    ) -> AppResult<()> {
        let changed = self.connection.execute(
            "UPDATE quiz_sessions SET current_position = ?1
             WHERE id = ?2 AND profile_id = ?3 AND status = 'active'
               AND ?1 >= 0
               AND ?1 < (SELECT COUNT(*) FROM session_questions WHERE session_id = ?2)",
            params![position, session_id, profile_id],
        )?;
        if changed != 1 {
            return Err(AppError::Validation("场次位置无效".into()));
        }
        Ok(())
    }

    pub fn finish_session(&mut self, input: FinishSessionInput) -> AppResult<SessionReportDto> {
        let tx = self.connection.transaction()?;
        let updated = tx.execute(
            "UPDATE quiz_sessions SET status = 'completed', completed_at = CURRENT_TIMESTAMP WHERE id = ?1 AND status = 'active'",
            [&input.session_id],
        )?;
        if updated == 0 {
            let completed: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM quiz_sessions WHERE id = ?1 AND status = 'completed')",
                [&input.session_id],
                |row| row.get(0),
            )?;
            if !completed {
                return Err(AppError::Validation("刷题场次不存在或已放弃".into()));
            }
        }
        let question_count: i64 = tx.query_row(
            "SELECT COUNT(*) FROM session_questions WHERE session_id = ?1",
            [&input.session_id],
            |row| row.get(0),
        )?;
        let (attempts, correct, wrong, elapsed_ms): (i64, i64, i64, i64) = tx.query_row(
            "SELECT COUNT(*), COALESCE(SUM(is_correct = 1), 0), COALESCE(SUM(is_correct = 0), 0), COALESCE(SUM(elapsed_ms), 0) FROM attempts WHERE session_id = ?1",
            [&input.session_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )?;
        tx.commit()?;
        let graded = correct + wrong;
        Ok(SessionReportDto {
            session_id: input.session_id,
            question_count,
            attempts,
            correct,
            wrong,
            accuracy: if graded > 0 {
                (correct * 100) / graded
            } else {
                0
            },
            elapsed_ms,
        })
    }

    pub fn submit_attempt(&mut self, input: SubmitAttemptInput) -> AppResult<AttemptResultDto> {
        let (question_type, answer, answer_status, explanation): (String, String, String, String) = self.connection.query_row(
            "SELECT question_type, json_extract(answer_data, '$.raw'), answer_status, explanation FROM questions WHERE id = ?1",
            [&input.question_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )?;
        let (is_correct, grading_method) = match input.manual_correct {
            Some(value) => (Some(value), "manual"),
            None if answer_status == "missing" => (None, "pending"),
            None => (
                Some(check_answer(&question_type, &answer, &input.user_answer)),
                "automatic",
            ),
        };
        let attempt_id = Uuid::new_v4().to_string();
        let tx = self.connection.transaction()?;
        tx.execute(
            "INSERT INTO attempts(id, session_id, profile_id, question_id, user_answer, is_correct, grading_method, elapsed_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![attempt_id, input.session_id, input.profile_id, input.question_id, input.user_answer, is_correct.map(i64::from), grading_method, input.elapsed_ms.max(0)],
        )?;
        update_progress(&tx, &input.profile_id, &input.question_id, is_correct)?;
        let progress = read_progress(&tx, &input.profile_id, &input.question_id)?;
        tx.commit()?;
        Ok(AttemptResultDto {
            attempt_id,
            is_correct,
            grading_method: grading_method.into(),
            answer,
            answer_status,
            explanation,
            progress,
        })
    }

    pub fn override_attempt(&mut self, input: OverrideAttemptInput) -> AppResult<AttemptResultDto> {
        let (profile_id, question_id, answer, answer_status, explanation): (String, String, String, String, String) = self.connection.query_row(
            "SELECT a.profile_id, a.question_id, json_extract(q.answer_data, '$.raw'), q.answer_status, q.explanation FROM attempts a JOIN questions q ON q.id = a.question_id WHERE a.id = ?1",
            [&input.attempt_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
        )?;
        let tx = self.connection.transaction()?;
        tx.execute(
            "UPDATE attempts SET is_correct = ?1, grading_method = 'manual' WHERE id = ?2",
            params![i64::from(input.is_correct), input.attempt_id],
        )?;
        rebuild_progress(&tx, &profile_id, &question_id, input.is_correct)?;
        let progress = read_progress(&tx, &profile_id, &question_id)?;
        tx.commit()?;
        Ok(AttemptResultDto {
            attempt_id: input.attempt_id,
            is_correct: Some(input.is_correct),
            grading_method: "manual".into(),
            answer,
            answer_status,
            explanation,
            progress,
        })
    }

    pub fn set_progress_status(
        &self,
        profile_id: &str,
        question_id: &str,
        status: &str,
    ) -> AppResult<ProgressDto> {
        if !["new", "mastered", "weak", "mistake"].contains(&status) {
            return Err(AppError::Validation("无效的题目状态".into()));
        }
        self.connection.execute(
            "INSERT INTO question_progress(profile_id, question_id, status) VALUES (?1, ?2, ?3) ON CONFLICT(profile_id, question_id) DO UPDATE SET status = excluded.status, updated_at = CURRENT_TIMESTAMP",
            params![profile_id, question_id, status],
        )?;
        read_progress(&self.connection, profile_id, question_id)
    }

    // ── Import job methods ──

    pub fn create_import_job(&mut self, input: &CreateImportJobInput) -> AppResult<ImportJobDto> {
        if input.sources.is_empty() {
            return Err(AppError::Validation("至少需要一个来源".into()));
        }
        let id = Uuid::new_v4().to_string();
        // Persist the selected sources in their own column so the discovering
        // stage can recover them regardless of later diagnostics writes/retries.
        let sources_json = serde_json::to_string(&input.sources)?;
        let tx = self.connection.transaction()?;
        tx.execute(
            "INSERT INTO import_jobs(id, profile_id, bank_id, provider, account_id, stage, status, progress, sources_json)
             VALUES (?1, ?2, ?3, ?4, ?5, 'queued', 'queued', 0, ?6)",
            params![id, input.profile_id, input.bank_id, input.provider, input.account_id, sources_json],
        )?;
        tx.commit()?;
        self.get_import_job(&id)
    }

    /// Recover the remote sources selected when the import job was created.
    pub fn get_import_job_sources(&self, job_id: &str) -> AppResult<Vec<ImportSourceInput>> {
        let sources_json: Option<String> = self.connection.query_row(
            "SELECT sources_json FROM import_jobs WHERE id = ?1",
            [job_id],
            |row| row.get(0),
        )?;
        Ok(sources_json
            .and_then(|json| serde_json::from_str::<Vec<ImportSourceInput>>(&json).ok())
            .unwrap_or_default())
    }

    pub fn get_import_job(&self, job_id: &str) -> AppResult<ImportJobDto> {
        let (
            profile_id,
            bank_id,
            provider,
            account_id,
            stage,
            status,
            progress,
            retry_count,
            diagnostics_json,
            cancel_requested,
        ): (
            String,
            String,
            Option<String>,
            Option<String>,
            String,
            String,
            i64,
            i64,
            Option<String>,
            i64,
        ) = self.connection.query_row(
            "SELECT profile_id, bank_id, provider, account_id, stage, status, progress,
                    retry_count, diagnostics_json, cancel_requested
             FROM import_jobs WHERE id = ?1",
            [job_id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                    row.get(7)?,
                    row.get(8)?,
                    row.get(9)?,
                ))
            },
        )?;

        let diagnostics: Option<Vec<String>> =
            diagnostics_json.and_then(|json| serde_json::from_str(&json).ok());

        let candidates = self.get_candidates_for_job(job_id)?;

        Ok(ImportJobDto {
            id: job_id.into(),
            profile_id,
            bank_id,
            provider,
            account_id,
            stage,
            status,
            progress,
            retry_count,
            diagnostics,
            cancel_requested: cancel_requested != 0,
            candidates,
        })
    }

    pub fn list_import_jobs(&self, profile_id: &str) -> AppResult<Vec<ImportJobDto>> {
        let mut statement = self
            .connection
            .prepare("SELECT id FROM import_jobs WHERE profile_id = ?1 ORDER BY created_at DESC")?;
        let ids: Vec<String> = statement
            .query_map([profile_id], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        ids.iter().map(|id| self.get_import_job(id)).collect()
    }

    pub fn update_import_job_stage(
        &self,
        job_id: &str,
        stage: &str,
        progress: i64,
        diagnostics: Option<&[String]>,
    ) -> AppResult<()> {
        let diagnostics_json = diagnostics.map(|d| serde_json::to_string(d)).transpose()?;
        self.connection.execute(
            "UPDATE import_jobs SET stage = ?1, progress = ?2, diagnostics_json = ?3, updated_at = CURRENT_TIMESTAMP WHERE id = ?4",
            params![stage, progress, diagnostics_json, job_id],
        )?;
        Ok(())
    }

    pub fn request_cancel_import_job(&self, job_id: &str) -> AppResult<()> {
        self.connection.execute(
            "UPDATE import_jobs SET cancel_requested = 1, updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
            [job_id],
        )?;
        Ok(())
    }

    pub fn reset_job_for_retry(&self, job_id: &str) -> AppResult<()> {
        self.connection.execute(
            "UPDATE import_jobs SET stage = 'authenticating', retry_count = retry_count + 1, cancel_requested = 0, updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
            [job_id],
        )?;
        Ok(())
    }

    pub fn ensure_platform_account(
        &self,
        id: &str,
        provider: &str,
        display_name: &str,
    ) -> AppResult<()> {
        self.connection.execute(
            "INSERT OR IGNORE INTO platform_accounts(id, provider, display_name, auth_method, status)
             VALUES (?1, ?2, ?3, 'webview', 'connected')",
            params![id, provider, display_name],
        )?;
        Ok(())
    }

    pub fn snapshot_exists_on_disk(sha256: &str, data_dir: &Path) -> bool {
        data_dir
            .join("snapshots")
            .join(format!("{sha256}.bin"))
            .exists()
    }

    pub fn save_snapshot_to_disk(snapshot: &RemoteSnapshot, data_dir: &Path) -> AppResult<String> {
        let snap_dir = data_dir.join("snapshots");
        fs::create_dir_all(&snap_dir)?;
        let path = snap_dir.join(format!("{}.bin", snapshot.sha256));
        if !path.exists() {
            fs::write(&path, &snapshot.raw_bytes)?;
        }
        Ok(path.to_string_lossy().into_owned())
    }

    pub fn insert_candidates(
        &self,
        job_id: &str,
        questions: &[RemoteQuestion],
    ) -> AppResult<Vec<ImportCandidateDto>> {
        let mut candidates = Vec::new();
        for (idx, q) in questions.iter().enumerate() {
            let id = Uuid::new_v4().to_string();
            let normalized_json = serde_json::to_string(q)?;
            let validation: Vec<String> = if q.supported {
                q.diagnostics.clone()
            } else {
                vec!["不支持的题型".into()]
            };
            let validation_json = serde_json::to_string(&validation)?;
            self.connection.execute(
                "INSERT INTO import_candidates(id, import_job_id, ordinal, normalized_question_json, validation_json)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, job_id, idx as i64, normalized_json, validation_json],
            )?;
            candidates.push(ImportCandidateDto {
                id,
                import_job_id: job_id.into(),
                ordinal: idx as i64,
                remote_id: q.remote_id.clone(),
                question_type: q.question_type.clone(),
                supported: q.supported,
                stem: q.stem.clone(),
                options: q.options.clone(),
                answer: q.answer.clone(),
                answer_confidence: serde_json::to_string(&q.answer_confidence)
                    .unwrap_or_default()
                    .trim_matches('"')
                    .to_owned(),
                analysis: q.analysis.clone(),
                diagnostics: validation,
                decision: "pending".into(),
                duplicate_of_question_id: None,
            });
        }
        Ok(candidates)
    }

    pub fn update_candidate_decisions(
        &self,
        job_id: &str,
        decisions: &[CandidateDecisionInput],
    ) -> AppResult<()> {
        for d in decisions {
            let changed = self.connection.execute(
                "UPDATE import_candidates SET decision = ?1, updated_at = CURRENT_TIMESTAMP
                 WHERE id = ?2 AND import_job_id = ?3",
                params![d.decision, d.candidate_id, job_id],
            )?;
            if changed == 0 {
                return Err(AppError::Validation(format!(
                    "候选题目 {} 不属于当前导入任务",
                    d.candidate_id
                )));
            }
        }
        Ok(())
    }

    pub fn commit_imported_questions(
        &mut self,
        job_id: &str,
        bank_id: &str,
        _data_dir: &Path,
    ) -> AppResult<Vec<String>> {
        let mut stmt = self.connection.prepare(
            "SELECT id, normalized_question_json FROM import_candidates
             WHERE import_job_id = ?1 AND decision = 'accepted' ORDER BY ordinal",
        )?;
        let rows = stmt
            .query_map([job_id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        drop(stmt);
        let accepted = rows;

        if accepted.is_empty() {
            return Err(AppError::Validation("没有已接受的候选题目可导入".into()));
        }

        let tx = self.connection.transaction()?;
        let mut question_ids = Vec::new();

        for (candidate_id, normalized_json) in &accepted {
            let question: RemoteQuestion = serde_json::from_str(normalized_json)
                .map_err(|e| AppError::Validation(format!("候选题目数据损坏: {e}")))?;

            let question_id = Uuid::new_v4().to_string();
            let fingerprint = compute_question_fingerprint(&question);

            // Check for existing duplicate
            let duplicate_id: Option<String> = tx
                .query_row(
                    "SELECT id FROM questions WHERE duplicate_fingerprint = ?1 AND archived_at IS NULL LIMIT 1",
                    [&fingerprint],
                    |row| row.get(0),
                )
                .optional()?;

            if let Some(ref dup_id) = duplicate_id {
                tx.execute(
                    "UPDATE import_candidates SET duplicate_of_question_id = ?1, updated_at = CURRENT_TIMESTAMP WHERE id = ?2",
                    params![dup_id, candidate_id],
                )?;
                continue;
            }

            let answer = question.answer.clone().unwrap_or_default();
            let answer_status = match question.answer_confidence {
                crate::platforms::AnswerConfidence::Official => "official",
                crate::platforms::AnswerConfidence::StudentMarkedUnverified => {
                    "student_marked_unverified"
                }
                crate::platforms::AnswerConfidence::Missing => "missing",
            };

            tx.execute(
                "INSERT INTO questions(id, legacy_id, bank_id, source_label, question_type, stem, score, answer_data, answer_status, source_submitted_answer, explanation, duplicate_fingerprint)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    question_id,
                    question_id.clone(),
                    bank_id,
                    format!("import:{}", &question.remote_id),
                    question.question_type,
                    question.stem,
                    0.0,
                    json!({"raw": answer}).to_string(),
                    answer_status,
                    "",
                    question.analysis.unwrap_or_default(),
                    fingerprint,
                ],
            )?;

            // Insert options
            for (pos, opt_text) in question.options.iter().enumerate() {
                let key = option_key(opt_text, pos);
                let option_id = Uuid::new_v4().to_string();
                let is_correct = if question.question_type == "true_false" {
                    let opt_answer = opt_text.trim_start_matches(|c: char| {
                        c.is_ascii_alphabetic() || ".．、 ".contains(c)
                    });
                    normalize_judge(opt_answer) == normalize_judge(&answer)
                } else {
                    let answer_letters: Vec<char> = answer
                        .to_uppercase()
                        .chars()
                        .filter(|c| c.is_ascii_uppercase())
                        .collect();
                    answer_letters.contains(&key.chars().next().unwrap_or_default())
                };
                tx.execute(
                    "INSERT INTO question_options(id, question_id, option_key, content, position, is_correct)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![option_id, question_id, key, opt_text, pos as i64, i64::from(is_correct)],
                )?;
            }

            // Insert answer aliases for fill_blank
            if question.question_type == "fill_blank" && !answer.is_empty() {
                for (pos, alias) in answer_candidates(&answer).iter().enumerate() {
                    tx.execute(
                        "INSERT OR IGNORE INTO answer_aliases(id, question_id, slot_index, answer, normalized_answer)
                         VALUES (?1, ?2, 0, ?3, ?4)",
                        params![Uuid::new_v4().to_string(), question_id, alias, normalize_free(alias)],
                    )?;
                    if pos > 50 {
                        break;
                    }
                }
            }

            // Create source_file entry for the remote source
            let source_file_id = Uuid::new_v4().to_string();
            let source_label = format!("chaoxing:{}", question.source_id);
            let source_sha = format!("{:x}", Sha256::digest(source_file_id.as_bytes()));
            tx.execute(
                "INSERT INTO source_files(id, original_name, source_type, sha256, size_bytes, storage_path, parse_status)
                 VALUES (?1, ?2, 'chaoxing_import', ?3, 0, '', 'parsed')",
                params![source_file_id, source_label, source_sha],
            )?;

            // Insert question origin
            tx.execute(
                "INSERT INTO question_origins(id, question_id, source_file_id, original_number, source_locator, raw_snapshot)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    Uuid::new_v4().to_string(),
                    question_id,
                    source_file_id,
                    question.ordinal,
                    question.raw_location,
                    normalized_json,
                ],
            )?;

            tx.execute(
                "UPDATE import_candidates SET duplicate_of_question_id = NULL, updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
                [candidate_id],
            )?;

            question_ids.push(question_id);
        }

        tx.execute(
            "UPDATE import_jobs SET stage = 'completed', status = 'completed', progress = 100, updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
            [job_id],
        )?;
        tx.commit()?;

        Ok(question_ids)
    }

    fn get_candidates_for_job(&self, job_id: &str) -> AppResult<Vec<ImportCandidateDto>> {
        let mut stmt = self.connection.prepare(
            "SELECT id, import_job_id, ordinal, normalized_question_json, validation_json, decision, duplicate_of_question_id
             FROM import_candidates WHERE import_job_id = ?1 ORDER BY ordinal",
        )?;
        let rows = stmt.query_map([job_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, Option<String>>(6)?,
            ))
        })?;

        let mut candidates = Vec::new();
        for row in rows {
            let (
                id,
                import_job_id,
                ordinal,
                normalized_json,
                validation_json,
                decision,
                duplicate_of,
            ) = row?;
            let question: RemoteQuestion =
                serde_json::from_str(&normalized_json).unwrap_or_else(|_| RemoteQuestion {
                    remote_id: "corrupted".into(),
                    source_id: "".into(),
                    ordinal,
                    question_type: "single_choice".into(),
                    supported: false,
                    stem: "数据损坏".into(),
                    options: vec![],
                    answer: None,
                    answer_confidence: crate::platforms::AnswerConfidence::Missing,
                    analysis: None,
                    diagnostics: vec!["候选数据无法解析".into()],
                    raw_location: "".into(),
                });
            let diagnostics: Vec<String> = validation_json
                .and_then(|j| serde_json::from_str(&j).ok())
                .unwrap_or_default();
            candidates.push(ImportCandidateDto {
                id,
                import_job_id,
                ordinal,
                remote_id: question.remote_id,
                question_type: question.question_type,
                supported: question.supported,
                stem: question.stem,
                options: question.options,
                answer: question.answer,
                answer_confidence: serde_json::to_string(&question.answer_confidence)
                    .unwrap_or_default()
                    .trim_matches('"')
                    .to_owned(),
                analysis: question.analysis,
                diagnostics,
                decision,
                duplicate_of_question_id: duplicate_of,
            });
        }
        Ok(candidates)
    }
}

fn validate_option_order(
    connection: &Connection,
    question_id: &str,
    option_order: &[String],
) -> AppResult<()> {
    let mut statement = connection.prepare(
        "SELECT option_key FROM question_options WHERE question_id = ?1 ORDER BY position",
    )?;
    let canonical = statement
        .query_map([question_id], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    let mut expected = canonical.clone();
    let mut actual = option_order.to_vec();
    expected.sort();
    actual.sort();
    if expected != actual || canonical.len() != option_order.len() {
        return Err(AppError::Validation(format!(
            "题目 {question_id} 的选项显示顺序无效"
        )));
    }
    Ok(())
}

fn validate_preferences(
    mut preferences: ProfilePreferencesDto,
) -> AppResult<ProfilePreferencesDto> {
    if !(0.17..=0.34).contains(&preferences.stats_ratio) {
        return Err(AppError::Validation(
            "统计面板比例必须在 0.17 到 0.34 之间".into(),
        ));
    }
    if preferences.option_labels.len() != 9 {
        return Err(AppError::Validation("选项标记必须恰好提供 9 个值".into()));
    }
    let trimmed_labels: Vec<String> = preferences
        .option_labels
        .iter()
        .map(|label| label.trim().to_owned())
        .collect();
    if trimmed_labels.iter().any(String::is_empty) {
        return Err(AppError::Validation("选项标记不能为空".into()));
    }
    let normalized_labels: HashSet<String> = trimmed_labels
        .iter()
        .map(|label| label.to_lowercase())
        .collect();
    if normalized_labels.len() != 9 {
        return Err(AppError::Validation(
            "选项标记忽略大小写和首尾空格后必须唯一".into(),
        ));
    }
    if !preferences.key_bindings.is_object() {
        return Err(AppError::Validation(
            "快捷键配置必须是动作到按键数组的对象".into(),
        ));
    }
    preferences.option_labels = trimmed_labels;
    Ok(preferences)
}

fn prepare_source_files(
    seed: &LegacySeed,
    resource_dir: Option<&Path>,
    data_dir: &Path,
) -> AppResult<HashMap<String, String>> {
    let mut paths = HashMap::new();
    for source in &seed.sources {
        if let Some(resource_dir) = resource_dir {
            let candidates = [
                resource_dir
                    .join("resources")
                    .join("legacy-sources")
                    .join(&source.original_name),
                resource_dir
                    .join("legacy-sources")
                    .join(&source.original_name),
            ];
            if let Some(origin) = candidates.iter().find(|path| path.exists()) {
                let target = data_dir
                    .join("sources")
                    .join(&source.sha256)
                    .join(&source.original_name);
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)?;
                }
                if !target.exists() || file_sha256(&target)? != source.sha256 {
                    fs::copy(origin, &target)?;
                }
                let actual_hash = file_sha256(&target)?;
                if actual_hash != source.sha256 {
                    return Err(AppError::Validation(format!(
                        "source file hash mismatch after restore: {}",
                        source.original_name
                    )));
                }
                paths.insert(source.id.clone(), target.to_string_lossy().into_owned());
                continue;
            }
            return Err(AppError::Validation(format!(
                "bundled source file is missing: {}",
                source.original_name
            )));
        }
        paths.insert(
            source.id.clone(),
            format!("seed://{}", source.original_name),
        );
    }
    Ok(paths)
}

fn file_sha256(path: &Path) -> AppResult<String> {
    let mut reader = BufReader::new(fs::File::open(path)?);
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn insert_seed(
    tx: &Transaction<'_>,
    seed: &LegacySeed,
    storage_paths: &HashMap<String, String>,
) -> AppResult<()> {
    tx.execute(
        "INSERT INTO profiles(id, name, is_active) VALUES (?1, ?2, 1)",
        params![seed.default_profile.id, seed.default_profile.name],
    )?;
    tx.execute(
        "INSERT INTO question_banks(id, name, description, subject_id) VALUES (?1, ?2, ?3, 'subject-java')",
        params![seed.bank.id, seed.bank.name, seed.bank.description],
    )?;
    for source in &seed.sources {
        tx.execute(
            "INSERT INTO source_files(id, original_name, source_type, sha256, size_bytes, storage_path, parse_status) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![source.id, source.original_name, source.source_type, source.sha256, source.size_bytes as i64, storage_paths[&source.id], source.parse_status],
        )?;
    }
    for question in &seed.questions {
        let id = Uuid::new_v5(&UUID_NAMESPACE, question.id.as_bytes()).to_string();
        tx.execute(
            "INSERT INTO questions(id, legacy_id, bank_id, source_label, question_type, stem, score, answer_data, answer_status, source_submitted_answer, explanation, duplicate_fingerprint) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![id, question.id, seed.bank.id, question.source, question.question_type, question.stem, question.score, json!({"raw": question.answer}).to_string(), question.answer_status, question.student_answer, question.analysis, question.duplicate_fingerprint],
        )?;
        let answer_letters = question.answer.to_uppercase();
        for (position, option) in question.options.iter().enumerate() {
            let key = option_key(option, position);
            let option_id = Uuid::new_v5(
                &UUID_NAMESPACE,
                format!("{}:{}", question.id, key).as_bytes(),
            )
            .to_string();
            let is_correct = if question.question_type == "true_false" {
                let option_answer = option.trim_start_matches(|character: char| {
                    character.is_ascii_alphabetic() || ".．、 ".contains(character)
                });
                normalize_judge(option_answer) == normalize_judge(&question.answer)
            } else {
                answer_letters.contains(&key)
            };
            tx.execute(
                "INSERT INTO question_options(id, question_id, option_key, content, position, is_correct) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![option_id, id, key, option, position as i64, i64::from(is_correct)],
            )?;
        }
        if question.question_type == "fill_blank" {
            for (position, alias) in answer_candidates(&question.answer).iter().enumerate() {
                tx.execute(
                    "INSERT OR IGNORE INTO answer_aliases(id, question_id, slot_index, answer, normalized_answer) VALUES (?1, ?2, 0, ?3, ?4)",
                    params![Uuid::new_v4().to_string(), id, alias, normalize_free(alias)],
                )?;
                if position > 50 {
                    break;
                }
            }
        }
        tx.execute(
            "INSERT INTO question_origins(id, question_id, source_file_id, original_number, source_locator, raw_snapshot) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![Uuid::new_v4().to_string(), id, question.source_file_id, question.number, format!("question:{}", question.number), serde_json::to_string(question)?],
        )?;
    }
    tx.execute(
        "INSERT INTO app_metadata(key, value) VALUES ('legacy_seed_v1', ?1)",
        [json!({"questions": seed.audit.total, "sources": seed.audit.source_files}).to_string()],
    )?;
    Ok(())
}

fn update_progress(
    tx: &Transaction<'_>,
    profile_id: &str,
    question_id: &str,
    correct: Option<bool>,
) -> AppResult<()> {
    let current = tx.query_row(
        "SELECT attempts_count, correct_count, wrong_count, consecutive_correct, status, last_reviewed_at FROM question_progress WHERE profile_id = ?1 AND question_id = ?2",
        params![profile_id, question_id],
        |row| Ok(ProgressDto { attempts: row.get(0)?, correct: row.get(1)?, wrong: row.get(2)?, consecutive_correct: row.get(3)?, status: row.get(4)?, last_reviewed_at: row.get(5)? }),
    ).optional()?;
    let mut progress = current.unwrap_or_default();
    progress.attempts += 1;
    match correct {
        Some(true) => {
            progress.correct += 1;
            progress.consecutive_correct += 1;
            if progress.status == "mistake" {
                progress.status = "weak".into();
            }
        }
        Some(false) => {
            progress.wrong += 1;
            progress.consecutive_correct = 0;
            progress.status = "mistake".into();
        }
        None => {}
    }
    tx.execute(
        "INSERT INTO question_progress(profile_id, question_id, attempts_count, correct_count, wrong_count, consecutive_correct, status, last_reviewed_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, CURRENT_TIMESTAMP) ON CONFLICT(profile_id, question_id) DO UPDATE SET attempts_count = excluded.attempts_count, correct_count = excluded.correct_count, wrong_count = excluded.wrong_count, consecutive_correct = excluded.consecutive_correct, status = excluded.status, last_reviewed_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP",
        params![profile_id, question_id, progress.attempts, progress.correct, progress.wrong, progress.consecutive_correct, progress.status],
    )?;
    Ok(())
}

fn read_progress(
    connection: &Connection,
    profile_id: &str,
    question_id: &str,
) -> AppResult<ProgressDto> {
    Ok(connection.query_row(
        "SELECT attempts_count, correct_count, wrong_count, consecutive_correct, status, last_reviewed_at FROM question_progress WHERE profile_id = ?1 AND question_id = ?2",
        params![profile_id, question_id],
        |row| Ok(ProgressDto { attempts: row.get(0)?, correct: row.get(1)?, wrong: row.get(2)?, consecutive_correct: row.get(3)?, status: row.get(4)?, last_reviewed_at: row.get(5)? }),
    )?)
}

fn rebuild_progress(
    tx: &Transaction<'_>,
    profile_id: &str,
    question_id: &str,
    latest_correct: bool,
) -> AppResult<()> {
    let mut statement = tx.prepare(
        "SELECT is_correct FROM attempts WHERE profile_id = ?1 AND question_id = ?2 ORDER BY answered_at, id",
    )?;
    let results = statement
        .query_map(params![profile_id, question_id], |row| {
            row.get::<_, Option<bool>>(0)
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let correct = results.iter().filter(|value| **value == Some(true)).count() as i64;
    let wrong = results
        .iter()
        .filter(|value| **value == Some(false))
        .count() as i64;
    let consecutive_correct = results
        .iter()
        .rev()
        .take_while(|value| **value == Some(true))
        .count() as i64;
    let current_status: String = tx
        .query_row(
            "SELECT status FROM question_progress WHERE profile_id = ?1 AND question_id = ?2",
            params![profile_id, question_id],
            |row| row.get(0),
        )
        .optional()?
        .unwrap_or_else(|| "new".into());
    let status = if !latest_correct {
        "mistake"
    } else if current_status == "mistake" {
        "weak"
    } else {
        &current_status
    };
    tx.execute(
        "INSERT INTO question_progress(profile_id, question_id, attempts_count, correct_count, wrong_count, consecutive_correct, status, last_reviewed_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, CURRENT_TIMESTAMP) ON CONFLICT(profile_id, question_id) DO UPDATE SET attempts_count = excluded.attempts_count, correct_count = excluded.correct_count, wrong_count = excluded.wrong_count, consecutive_correct = excluded.consecutive_correct, status = excluded.status, last_reviewed_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP",
        params![profile_id, question_id, results.len() as i64, correct, wrong, consecutive_correct, status],
    )?;
    Ok(())
}

fn check_answer(question_type: &str, expected: &str, actual: &str) -> bool {
    match question_type {
        "single_choice" | "multiple_choice" => {
            letters(expected) == letters(actual) && !letters(expected).is_empty()
        }
        "true_false" => normalize_judge(expected) == normalize_judge(actual),
        _ => answer_candidates(expected)
            .iter()
            .any(|answer| normalize_free(answer) == normalize_free(actual)),
    }
}

fn letters(value: &str) -> String {
    let mut letters: Vec<char> = value
        .to_uppercase()
        .chars()
        .filter(|character| character.is_ascii_alphabetic())
        .collect();
    letters.sort_unstable();
    letters.dedup();
    letters.into_iter().collect()
}

fn normalize_judge(value: &str) -> String {
    match value.trim().to_lowercase().as_str() {
        "对" | "正确" | "true" | "t" => "对".into(),
        "错" | "错误" | "false" | "f" => "错".into(),
        other => other.into(),
    }
}

fn normalize_free(value: &str) -> String {
    value
        .to_lowercase()
        .chars()
        .filter(|character| !character.is_whitespace() && !";；,，.。．".contains(*character))
        .collect()
}

fn answer_candidates(answer: &str) -> Vec<String> {
    let cleaned = answer.replace("(1)", "").replace("（1）", "");
    let mut values = vec![cleaned.trim().to_owned()];
    values.extend(
        cleaned
            .split([';', '；', '、', '\n'])
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned),
    );
    values.sort();
    values.dedup();
    values.retain(|value| !value.is_empty());
    values
}

fn option_key(option: &str, position: usize) -> String {
    option
        .trim()
        .chars()
        .next()
        .filter(|value| value.is_ascii_alphabetic())
        .map(|value| value.to_ascii_uppercase().to_string())
        .unwrap_or_else(|| ((b'A' + position as u8) as char).to_string())
}

fn type_label(question_type: &str) -> &'static str {
    match question_type {
        "single_choice" => "单选题",
        "multiple_choice" => "多选题",
        "true_false" => "判断题",
        "fill_blank" => "填空题",
        _ => "未知题型",
    }
}

fn compute_question_fingerprint(question: &RemoteQuestion) -> String {
    let mut hasher = Sha256::new();
    hasher.update(question.question_type.as_bytes());
    hasher.update(b"|");
    hasher.update(question.stem.trim().to_lowercase().as_bytes());
    hasher.update(b"|");
    let mut sorted_options: Vec<&str> = question.options.iter().map(|o| o.trim()).collect();
    sorted_options.sort_unstable();
    for opt in sorted_options {
        hasher.update(opt.as_bytes());
        hasher.update(b"\x00");
    }
    hasher.update(b"|");
    if let Some(ref answer) = question.answer {
        hasher.update(answer.trim().to_lowercase().as_bytes());
    }
    format!("{:x}", hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_default_preferences(preferences: &ProfilePreferencesDto) {
        assert!(preferences.stats_visible);
        assert_eq!(preferences.stats_ratio, 0.22);
        assert!(!preferences.shuffle_options);
        assert_eq!(
            preferences.option_labels,
            ["A", "B", "C", "D", "E", "F", "G", "H", "I"]
        );
        assert_eq!(preferences.key_bindings, serde_json::json!({}));
    }

    fn session_question(question: &QuestionDto) -> SessionQuestionInput {
        SessionQuestionInput {
            question_id: question.id.clone(),
            option_order: question
                .options
                .iter()
                .map(|option| option.key.clone())
                .collect(),
        }
    }

    #[test]
    fn migration_v2_reconciles_subjects_and_active_sessions() {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(MIGRATION_0001).unwrap();
        connection
            .execute_batch(
                "INSERT INTO profiles(id, name) VALUES ('p1', 'Profile 1');
                 INSERT INTO question_banks(id, name) VALUES ('b1', 'Bank 1');
                 INSERT INTO quiz_sessions(id, profile_id, bank_id, mode, started_at)
                   VALUES ('old', 'p1', 'b1', 'quiz', '2026-01-01');
                 INSERT INTO quiz_sessions(id, profile_id, bank_id, mode, started_at)
                   VALUES ('new', 'p1', 'b1', 'quiz', '2026-01-02');",
            )
            .unwrap();

        connection.execute_batch(MIGRATION_0002).unwrap();

        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, 2);
        let subject_id: String = connection
            .query_row(
                "SELECT subject_id FROM question_banks WHERE id = 'b1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(subject_id, "subject-java");
        let active_sessions: Vec<String> = connection
            .prepare("SELECT id FROM quiz_sessions WHERE profile_id = 'p1' AND status = 'active'")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(active_sessions, ["new"]);
    }

    #[test]
    fn seed_is_idempotent_and_complete() {
        let mut database = Database::in_memory().unwrap();
        database.seed(None, Path::new("seed-data")).unwrap();
        let bootstrap = database.bootstrap().unwrap();
        assert_eq!(bootstrap.questions.len(), 374);
        assert_eq!(bootstrap.source_file_count, 11);
        assert_eq!(bootstrap.duplicate_group_count, 24);
        assert_eq!(bootstrap.profiles.len(), 1);
        let correct_judge_options: i64 = database
            .connection
            .query_row(
                "SELECT COUNT(*) FROM question_options o JOIN questions q ON q.id = o.question_id WHERE q.question_type = 'true_false' AND o.is_correct = 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(correct_judge_options, 120);
    }

    #[test]
    fn bootstrap_exposes_subject_sources_and_profile_preferences() {
        let database = Database::in_memory().unwrap();
        let bootstrap = database.bootstrap().unwrap();

        assert_eq!(bootstrap.subjects.len(), 1);
        assert_eq!(bootstrap.subjects[0].id, "subject-java");
        assert_eq!(bootstrap.subjects[0].question_count, 374);
        assert_eq!(bootstrap.subjects[0].source_count, 9);
        assert_eq!(bootstrap.subjects[0].bank_count, 1);
        assert_eq!(bootstrap.banks[0].subject_id, "subject-java");
        assert_eq!(bootstrap.sources.len(), 11);
        assert_eq!(bootstrap.questions.len(), 374);
        assert!(bootstrap
            .questions
            .iter()
            .all(|question| !question.source_file_ids.is_empty()));
        assert_default_preferences(&bootstrap.preferences);
        assert!(bootstrap.active_session.is_none());
        assert_eq!(bootstrap.stats.attempts, 0);
        assert_eq!(bootstrap.stats.accuracy, None);
        assert_eq!(bootstrap.source_file_count, 11);
        assert_eq!(bootstrap.duplicate_group_count, 24);
    }

    #[test]
    fn preferences_are_isolated_by_profile() {
        let mut database = Database::in_memory().unwrap();
        let first = database.bootstrap().unwrap().active_profile_id;
        let second = database.create_profile("第二档案").unwrap().id;

        database
            .save_preferences(SavePreferencesInput {
                profile_id: second.clone(),
                preferences: ProfilePreferencesDto {
                    stats_visible: false,
                    ..Default::default()
                },
            })
            .unwrap();

        assert!(database.load_preferences(&first).unwrap().stats_visible);
        assert!(!database.load_preferences(&second).unwrap().stats_visible);
    }

    #[test]
    fn malformed_persisted_preference_json_falls_back_without_preventing_bootstrap() {
        let database = Database::in_memory().unwrap();
        let profile_id = database.bootstrap().unwrap().active_profile_id;
        database
            .connection
            .execute(
                "INSERT INTO profile_preferences(profile_id, key, value_json) VALUES (?1, 'quizdesk.preferences.v1', '{not-json')",
                [&profile_id],
            )
            .unwrap();

        let bootstrap = database.bootstrap().unwrap();

        assert_eq!(bootstrap.active_profile_id, profile_id);
        assert_default_preferences(&bootstrap.preferences);
        assert_eq!(bootstrap.questions.len(), 374);
    }

    #[test]
    fn typed_invalid_persisted_preferences_fall_back_to_defaults() {
        let database = Database::in_memory().unwrap();
        let profile_id = database.bootstrap().unwrap().active_profile_id;
        let invalid_values = [
            serde_json::json!({
                "statsVisible": false,
                "statsRatio": 0.9,
                "shuffleOptions": true,
                "optionLabels": ["A", "B", "C", "D", "E", "F", "G", "H", "I"],
                "keyBindings": {}
            }),
            serde_json::json!({
                "statsVisible": false,
                "statsRatio": 0.22,
                "shuffleOptions": true,
                "optionLabels": ["A", "B", "C", "D", "E", "F", "G", "H", "a"],
                "keyBindings": {}
            }),
            serde_json::json!({
                "statsVisible": false,
                "statsRatio": 0.22,
                "shuffleOptions": true,
                "optionLabels": ["A", "B", "C", "D", "E", "F", "G", "H", "I"],
                "keyBindings": []
            }),
        ];

        for value in invalid_values {
            database
                .connection
                .execute(
                    "INSERT INTO profile_preferences(profile_id, key, value_json, updated_at)
                     VALUES (?1, 'quizdesk.preferences.v1', ?2, CURRENT_TIMESTAMP)
                     ON CONFLICT(profile_id, key) DO UPDATE SET value_json = excluded.value_json, updated_at = CURRENT_TIMESTAMP",
                    params![profile_id, value.to_string()],
                )
                .unwrap();

            assert_default_preferences(&database.bootstrap().unwrap().preferences);
        }
    }

    #[test]
    fn save_preferences_rejects_out_of_range_stats_ratio() {
        let mut database = Database::in_memory().unwrap();
        let profile_id = database.bootstrap().unwrap().active_profile_id;

        for stats_ratio in [0.169, 0.341] {
            let error = database
                .save_preferences(SavePreferencesInput {
                    profile_id: profile_id.clone(),
                    preferences: ProfilePreferencesDto {
                        stats_ratio,
                        ..Default::default()
                    },
                })
                .unwrap_err();
            assert!(matches!(error, AppError::Validation(_)));
            assert!(error.to_string().contains("统计面板比例"));
        }
    }

    #[test]
    fn save_preferences_rejects_invalid_option_labels() {
        let mut database = Database::in_memory().unwrap();
        let profile_id = database.bootstrap().unwrap().active_profile_id;
        let invalid_labels = [
            vec!["A", "B", "C", "D", "E", "F", "G", "H"],
            vec!["A", "B", "C", "D", "E", "F", "G", "H", " a "],
            vec!["A", "B", "C", "D", "E", "F", "G", "H", "   "],
        ];

        for labels in invalid_labels {
            let error = database
                .save_preferences(SavePreferencesInput {
                    profile_id: profile_id.clone(),
                    preferences: ProfilePreferencesDto {
                        option_labels: labels.into_iter().map(str::to_owned).collect(),
                        ..Default::default()
                    },
                })
                .unwrap_err();
            assert!(matches!(error, AppError::Validation(_)));
            assert!(error.to_string().contains("选项标记"));
        }
    }

    #[test]
    fn save_preferences_requires_object_key_bindings() {
        let mut database = Database::in_memory().unwrap();
        let profile_id = database.bootstrap().unwrap().active_profile_id;
        let error = database
            .save_preferences(SavePreferencesInput {
                profile_id,
                preferences: ProfilePreferencesDto {
                    key_bindings: serde_json::json!([]),
                    ..Default::default()
                },
            })
            .unwrap_err();

        assert!(matches!(error, AppError::Validation(_)));
        assert!(error.to_string().contains("快捷键配置"));
    }

    #[test]
    fn save_preferences_uses_one_versioned_row_per_profile() {
        let mut database = Database::in_memory().unwrap();
        let profile_id = database.bootstrap().unwrap().active_profile_id;

        for stats_visible in [false, true] {
            database
                .save_preferences(SavePreferencesInput {
                    profile_id: profile_id.clone(),
                    preferences: ProfilePreferencesDto {
                        stats_visible,
                        ..Default::default()
                    },
                })
                .unwrap();
        }

        let rows: i64 = database
            .connection
            .query_row(
                "SELECT COUNT(*) FROM profile_preferences WHERE profile_id = ?1 AND key = 'quizdesk.preferences.v1'",
                [&profile_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(rows, 1);
        assert!(
            database
                .load_preferences(&profile_id)
                .unwrap()
                .stats_visible
        );
    }

    #[test]
    fn questions_with_multiple_origins_are_returned_once_with_stable_source_ids() {
        let database = Database::in_memory().unwrap();
        let bootstrap = database.bootstrap().unwrap();
        let profile_id = bootstrap.active_profile_id;
        let question = &bootstrap.questions[0];
        let second_source = bootstrap
            .sources
            .iter()
            .find(|source| !question.source_file_ids.contains(&source.id))
            .unwrap();
        database
            .connection
            .execute(
                "INSERT INTO question_origins(id, question_id, source_file_id, original_number, source_locator, raw_snapshot)
                 VALUES (?1, ?2, ?3, 99999, 'test:second-origin', '{}')",
                params![Uuid::new_v4().to_string(), question.id, second_source.id],
            )
            .unwrap();

        let questions = database.list_questions(&profile_id).unwrap();
        let reloaded = questions
            .iter()
            .find(|candidate| candidate.id == question.id)
            .unwrap();
        let mut expected = question.source_file_ids.clone();
        expected.push(second_source.id.clone());
        expected.sort();
        expected.dedup();

        assert_eq!(questions.len(), 374);
        assert_eq!(reloaded.source_file_ids, expected);
    }

    #[test]
    fn list_banks_rejects_missing_subject_assignment() {
        let database = Database::in_memory().unwrap();
        let bank_id = database.bootstrap().unwrap().banks[0].id.clone();
        database
            .connection
            .execute(
                "UPDATE question_banks SET subject_id = NULL WHERE id = ?1",
                [&bank_id],
            )
            .unwrap();

        let error = database.list_banks().unwrap_err();

        assert!(matches!(error, AppError::Validation(_)));
        assert!(error.to_string().contains(&bank_id));
        assert!(error.to_string().contains("subject"));
    }

    #[test]
    fn bootstrap_reports_active_session_and_profile_stats() {
        let mut database = Database::in_memory().unwrap();
        let initial = database.bootstrap().unwrap();
        let profile_id = initial.active_profile_id.clone();
        let bank_id = initial.banks[0].id.clone();
        let first = initial.questions[0].id.clone();
        let second = initial.questions[1].id.clone();
        let third = initial.questions[2].id.clone();
        let question_ids = vec![second.clone(), first.clone()];
        let questions = vec![
            session_question(&initial.questions[1]),
            session_question(&initial.questions[0]),
        ];
        let session = database
            .start_session(StartSessionInput {
                profile_id: profile_id.clone(),
                bank_id: bank_id.clone(),
                mode: "quiz".into(),
                replace_active: false,
                questions,
            })
            .unwrap();

        for (question_id, is_correct) in [(&first, true), (&second, false), (&first, true)] {
            database
                .submit_attempt(SubmitAttemptInput {
                    session_id: session.id.clone(),
                    profile_id: profile_id.clone(),
                    question_id: question_id.clone(),
                    user_answer: "test".into(),
                    elapsed_ms: 100,
                    manual_correct: Some(is_correct),
                })
                .unwrap();
        }
        database
            .set_progress_status(&profile_id, &first, "mastered")
            .unwrap();
        database
            .set_progress_status(&profile_id, &third, "weak")
            .unwrap();
        database
            .connection
            .execute(
                "UPDATE question_progress SET next_review_at = '2000-01-01 00:00:00' WHERE profile_id = ?1 AND question_id = ?2",
                params![profile_id, third],
            )
            .unwrap();

        let bootstrap = database.bootstrap().unwrap();
        let active = bootstrap.active_session.unwrap();

        assert_eq!(active.id, session.id);
        assert_eq!(active.bank_id, bank_id);
        assert_eq!(active.mode, "quiz");
        assert_eq!(active.current_position, 0);
        assert_eq!(
            active
                .questions
                .iter()
                .map(|question| question.question_id.clone())
                .collect::<Vec<_>>(),
            question_ids
        );
        assert_eq!(bootstrap.stats.attempts, 3);
        assert_eq!(bootstrap.stats.correct, 2);
        assert_eq!(bootstrap.stats.wrong, 1);
        assert_eq!(bootstrap.stats.accuracy, Some(67));
        assert_eq!(bootstrap.stats.mastered, 1);
        assert_eq!(bootstrap.stats.weak, 1);
        assert_eq!(bootstrap.stats.mistakes, 1);
        assert_eq!(bootstrap.stats.due_reviews, 1);
        assert!(bootstrap
            .questions
            .iter()
            .find(|question| question.id == first)
            .unwrap()
            .progress
            .last_reviewed_at
            .is_some());
    }

    #[test]
    fn session_persists_valid_option_order_and_position() {
        let mut database = Database::in_memory().unwrap();
        let bootstrap = database.bootstrap().unwrap();
        let profile_id = bootstrap.active_profile_id.clone();
        let question = bootstrap
            .questions
            .iter()
            .find(|item| item.options.len() >= 4)
            .unwrap()
            .clone();
        let mut reversed = question
            .options
            .iter()
            .map(|option| option.key.clone())
            .collect::<Vec<_>>();
        reversed.reverse();

        let session = database
            .start_session(StartSessionInput {
                profile_id: profile_id.clone(),
                bank_id: question.bank_id,
                mode: "quiz".into(),
                replace_active: false,
                questions: vec![SessionQuestionInput {
                    question_id: question.id,
                    option_order: reversed.clone(),
                }],
            })
            .unwrap();
        database
            .set_session_position(&session.id, &profile_id, 0)
            .unwrap();

        let active = database.active_session(&profile_id).unwrap().unwrap();
        assert_eq!(active.current_position, 0);
        assert_eq!(active.questions.len(), 1);
        assert_eq!(active.questions[0].option_order, reversed);
    }

    #[test]
    fn session_rejects_duplicate_foreign_or_incomplete_option_orders() {
        let mut database = Database::in_memory().unwrap();
        let bootstrap = database.bootstrap().unwrap();
        let question = bootstrap
            .questions
            .iter()
            .find(|item| item.options.len() >= 4)
            .unwrap()
            .clone();
        let canonical = question
            .options
            .iter()
            .map(|option| option.key.clone())
            .collect::<Vec<_>>();

        for option_order in [
            vec![canonical[0].clone(), canonical[0].clone()],
            vec![canonical[0].clone(), "FOREIGN".into()],
            canonical[..canonical.len() - 1].to_vec(),
        ] {
            let error = database
                .start_session(StartSessionInput {
                    profile_id: bootstrap.active_profile_id.clone(),
                    bank_id: question.bank_id.clone(),
                    mode: "quiz".into(),
                    replace_active: false,
                    questions: vec![SessionQuestionInput {
                        question_id: question.id.clone(),
                        option_order,
                    }],
                })
                .unwrap_err();
            assert!(error.to_string().contains("选项显示顺序无效"));
        }
    }

    #[test]
    fn session_requires_explicit_active_replacement_and_matching_bank() {
        let mut database = Database::in_memory().unwrap();
        let bootstrap = database.bootstrap().unwrap();
        let profile_id = bootstrap.active_profile_id.clone();
        let question = bootstrap.questions[0].clone();
        let input_question = SessionQuestionInput {
            question_id: question.id.clone(),
            option_order: question
                .options
                .iter()
                .map(|option| option.key.clone())
                .collect(),
        };
        let first = database
            .start_session(StartSessionInput {
                profile_id: profile_id.clone(),
                bank_id: question.bank_id.clone(),
                mode: "quiz".into(),
                replace_active: false,
                questions: vec![input_question.clone()],
            })
            .unwrap();

        let conflict = database
            .start_session(StartSessionInput {
                profile_id: profile_id.clone(),
                bank_id: question.bank_id.clone(),
                mode: "quiz".into(),
                replace_active: false,
                questions: vec![input_question.clone()],
            })
            .unwrap_err();
        assert!(conflict.to_string().contains("未完成场次"));

        let replacement = database
            .start_session(StartSessionInput {
                profile_id: profile_id.clone(),
                bank_id: question.bank_id.clone(),
                mode: "quiz".into(),
                replace_active: true,
                questions: vec![input_question.clone()],
            })
            .unwrap();
        let old_status: String = database
            .connection
            .query_row(
                "SELECT status FROM quiz_sessions WHERE id = ?1",
                [&first.id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(old_status, "abandoned");
        assert_eq!(
            database.active_session(&profile_id).unwrap().unwrap().id,
            replacement.id
        );

        database
            .connection
            .execute(
                "INSERT INTO question_banks(id, name, description, subject_id) VALUES ('other-bank', 'Other', '', 'subject-java')",
                [],
            )
            .unwrap();
        let mismatch = database
            .start_session(StartSessionInput {
                profile_id,
                bank_id: "other-bank".into(),
                mode: "quiz".into(),
                replace_active: true,
                questions: vec![input_question],
            })
            .unwrap_err();
        assert!(mismatch.to_string().contains("不属于当前题库"));
    }

    #[test]
    fn session_position_must_stay_within_the_active_session() {
        let mut database = Database::in_memory().unwrap();
        let bootstrap = database.bootstrap().unwrap();
        let profile_id = bootstrap.active_profile_id.clone();
        let bank_id = bootstrap.banks[0].id.clone();
        let questions = bootstrap
            .questions
            .iter()
            .take(2)
            .map(|question| SessionQuestionInput {
                question_id: question.id.clone(),
                option_order: question
                    .options
                    .iter()
                    .map(|option| option.key.clone())
                    .collect(),
            })
            .collect();
        let session = database
            .start_session(StartSessionInput {
                profile_id: profile_id.clone(),
                bank_id,
                mode: "quiz".into(),
                replace_active: false,
                questions,
            })
            .unwrap();

        database
            .set_session_position(&session.id, &profile_id, 1)
            .unwrap();
        assert_eq!(
            database
                .active_session(&profile_id)
                .unwrap()
                .unwrap()
                .current_position,
            1
        );
        assert!(database
            .set_session_position(&session.id, &profile_id, 2)
            .is_err());
        assert!(database
            .set_session_position(&session.id, "another-profile", 0)
            .is_err());
    }

    #[test]
    fn active_session_rejects_a_corrupted_saved_option_order() {
        let mut database = Database::in_memory().unwrap();
        let bootstrap = database.bootstrap().unwrap();
        let profile_id = bootstrap.active_profile_id.clone();
        let question = bootstrap
            .questions
            .iter()
            .find(|item| !item.options.is_empty())
            .unwrap()
            .clone();
        let session = database
            .start_session(StartSessionInput {
                profile_id: profile_id.clone(),
                bank_id: question.bank_id.clone(),
                mode: "quiz".into(),
                replace_active: false,
                questions: vec![session_question(&question)],
            })
            .unwrap();
        database
            .connection
            .execute(
                "UPDATE session_questions SET option_order_json = '[\"FOREIGN\"]' WHERE session_id = ?1",
                [&session.id],
            )
            .unwrap();

        let error = database.active_session(&profile_id).unwrap_err();
        assert!(error.to_string().contains("选项显示顺序无效"));
    }

    #[test]
    fn grading_handles_core_question_types() {
        assert!(check_answer("single_choice", "C", "c"));
        assert!(check_answer("multiple_choice", "AC", "C, A"));
        assert!(check_answer("true_false", "正确", "对"));
        assert!(check_answer(
            "fill_blank",
            "(1) include;\"include\"",
            "include"
        ));
        assert!(!check_answer("fill_blank", "include", "forward"));
    }

    #[test]
    fn manual_override_updates_one_attempt_and_profiles_are_isolated() {
        let mut database = Database::in_memory().unwrap();
        let first_bootstrap = database.bootstrap().unwrap();
        let profile_id = first_bootstrap.active_profile_id.clone();
        let bank_id = first_bootstrap.banks[0].id.clone();
        let question = first_bootstrap.questions[0].clone();
        let question_id = question.id.clone();
        let session = database
            .start_session(StartSessionInput {
                profile_id: profile_id.clone(),
                bank_id,
                mode: "quiz".into(),
                replace_active: false,
                questions: vec![session_question(&question)],
            })
            .unwrap();
        let session_id = session.id.clone();
        let attempt = database
            .submit_attempt(SubmitAttemptInput {
                session_id,
                profile_id: profile_id.clone(),
                question_id: question_id.clone(),
                user_answer: "A".into(),
                elapsed_ms: 1200,
                manual_correct: Some(false),
            })
            .unwrap();
        let corrected = database
            .override_attempt(OverrideAttemptInput {
                attempt_id: attempt.attempt_id,
                is_correct: true,
            })
            .unwrap();
        assert_eq!(corrected.progress.attempts, 1);
        assert_eq!(corrected.progress.correct, 1);
        assert_eq!(corrected.progress.wrong, 0);
        let report = database
            .finish_session(FinishSessionInput {
                session_id: session.id,
            })
            .unwrap();
        assert_eq!(report.attempts, 1);
        assert_eq!(report.correct, 1);
        assert_eq!(report.wrong, 0);

        let second = database.create_profile("第二档案").unwrap();
        assert!(database.create_profile("第二档案").is_err());
        let second_questions = database.list_questions(&second.id).unwrap();
        assert_eq!(second_questions[0].progress.attempts, 0);
        database.activate_profile(&profile_id).unwrap();
        let first_questions = database.list_questions(&profile_id).unwrap();
        assert_eq!(first_questions[0].progress.attempts, 1);
    }

    #[test]
    fn migration_v3_upgrades_v2_database() {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(MIGRATION_0001).unwrap();
        connection.execute_batch(MIGRATION_0002).unwrap();
        connection.execute_batch(MIGRATION_0003).unwrap();

        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, 3);

        connection
            .execute(
                "INSERT INTO platform_accounts(id, provider, display_name, auth_method, status)
                 VALUES ('a1', 'chaoxing', '测试账号', 'webview', 'connected')",
                [],
            )
            .unwrap();

        connection
            .execute(
                "INSERT INTO remote_sources(id, account_id, provider, remote_kind, course_id, title)
                 VALUES ('rs1', 'a1', 'chaoxing', 'self_test', 'c1', '自测1')",
                [],
            )
            .unwrap();

        // Duplicate remote identity should be rejected
        let duplicate = connection.execute(
            "INSERT INTO remote_sources(id, account_id, provider, remote_kind, course_id, title)
             VALUES ('rs2', 'a1', 'chaoxing', 'self_test', 'c1', '自测1v2')",
            [],
        );
        assert!(duplicate.is_err());

        // import_candidates require a valid import_job
        let no_job = connection.execute(
            "INSERT INTO import_candidates(id, import_job_id, ordinal, normalized_question_json)
             VALUES ('ic1', 'nonexistent', 0, '{}')",
            [],
        );
        assert!(no_job.is_err());
    }

    #[test]
    fn migration_v3_upgrades_v1_database() {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(MIGRATION_0001).unwrap();
        connection.execute_batch(MIGRATION_0003).unwrap();

        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, 3);
    }

    #[test]
    fn migration_v3_preserves_existing_import_jobs() {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(MIGRATION_0001).unwrap();
        connection
            .execute(
                "INSERT INTO import_jobs(id, status, progress) VALUES ('j1', 'queued', 0)",
                [],
            )
            .unwrap();
        connection.execute_batch(MIGRATION_0003).unwrap();

        let status: String = connection
            .query_row(
                "SELECT status FROM import_jobs WHERE id = 'j1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(status, "queued");
        let stage: String = connection
            .query_row("SELECT stage FROM import_jobs WHERE id = 'j1'", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(stage, "queued");
        let cancel: i64 = connection
            .query_row(
                "SELECT cancel_requested FROM import_jobs WHERE id = 'j1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(cancel, 0);
    }

    #[test]
    fn platform_accounts_has_no_credential_columns() {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(MIGRATION_0001).unwrap();
        connection.execute_batch(MIGRATION_0002).unwrap();
        connection.execute_batch(MIGRATION_0003).unwrap();

        let columns: Vec<String> = connection
            .prepare("PRAGMA table_info('platform_accounts')")
            .unwrap()
            .query_map([], |row| row.get::<_, String>(1))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();

        for column in &columns {
            let lower = column.to_lowercase();
            assert!(
                !lower.contains("password")
                    && !lower.contains("cookie")
                    && !lower.contains("token"),
                "platform_accounts must not contain credential column: {column}"
            );
        }
    }
}
