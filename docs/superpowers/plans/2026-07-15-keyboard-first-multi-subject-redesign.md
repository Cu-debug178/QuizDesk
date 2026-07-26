# QuizDesk Keyboard-First Multi-Subject Redesign Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Deliver the approved multi-subject home, multi-source quiz composer, safe option shuffling, profile-specific keybindings, and adjustable Learning Pulse quiz workspace without losing the existing 374 questions or learning records.

**Architecture:** Add a versioned SQLite migration and extend the Rust/Tauri contract first, then keep all filter, presentation, and keybinding rules in pure TypeScript modules shared by Pinia and the browser preview. Replace the monolithic `App.vue` with Vue Router views and focused feature components; mouse controls and keyboard shortcuts both dispatch stable action IDs.

**Tech Stack:** Vue 3, TypeScript, Pinia, Vue Router, Zod, Vitest, Tauri 2, Rust, rusqlite/SQLite, Playwright.

---

## Plan boundaries

This plan implements one coherent redesign in eleven independently testable commits. It does not implement the later import adapters, full question-bank editor, backup/restore UI, or APK packaging. The existing browser preview must remain behaviorally equivalent to Tauri for every feature in this plan.

## File map

### Database and Rust

- Create `src-tauri/migrations/0002_subjects_preferences_and_session_options.sql` — version 2 schema and legacy reconciliation.
- Modify `src-tauri/src/db.rs` — migration runner, new queries, preference persistence, active-session recovery, option-order validation.
- Modify `src-tauri/src/models.rs` — DTOs and command inputs.
- Modify `src-tauri/src/commands.rs` — preference/session commands.
- Modify `src-tauri/src/lib.rs` — register new commands.

### Frontend domain and services

- Modify `src/types/app.ts` — Zod schemas and shared types.
- Create `src/types/app.spec.ts` — contract regression tests.
- Modify `src/services/appService.ts` — typed Tauri/browser service facade.
- Modify `src/services/browserService.ts` — persistent preview parity.
- Create `src/features/quiz/questionFilter.ts` and `.spec.ts` — multi-source filter/draw rules.
- Create `src/features/quiz/optionPresentation.ts` and `.spec.ts` — stable display order and canonical answer mapping.
- Create `src/features/shortcuts/actionRegistry.ts` — stable action IDs/defaults.
- Create `src/features/shortcuts/keybindingValidation.ts` and `.spec.ts` — chords, contexts, conflicts.
- Create `src/features/shortcuts/keyboardDispatcher.ts` and `.spec.ts` — IME-safe dispatch.

### Vue application

- Modify `src/main.ts` — install router.
- Replace `src/App.vue` — initialization/error boundary plus router outlet.
- Create `src/app/router.ts` and `src/app/AppShell.vue`.
- Create `src/stores/workspace.ts`, modify `src/stores/quiz.ts`, create `src/stores/preferences.ts`.
- Create `src/views/SubjectsView.vue`, `SubjectDetailView.vue`, `QuizView.vue`, `ShortcutSettingsView.vue`.
- Create `src/features/subjects/SubjectCard.vue`.
- Create `src/features/quiz/QuizComposerDrawer.vue`, `QuestionCanvas.vue`, `OptionList.vue`, `LearningPulsePane.vue`, `ResizableSplitPane.vue`, `SessionReport.vue`.
- Create `src/features/shortcuts/ShortcutRecorder.vue`.
- Replace `src/style.css` and create `src/styles/tokens.css`, `src/styles/shell.css`, `src/styles/quiz.css`.

### End-to-end tests and docs

- Replace `tests/e2e/keyboard-quiz.spec.ts` with the new routed flow.
- Create `tests/e2e/subjects-and-composer.spec.ts` and `tests/e2e/preferences-and-shuffle.spec.ts`.
- Update `README.md` with the new navigation and keyboard configuration workflow.

---

### Task 1: Add the version 2 SQLite migration

**Files:**
- Create: `src-tauri/migrations/0002_subjects_preferences_and_session_options.sql`
- Modify: `src-tauri/src/db.rs`
- Test: `src-tauri/src/db.rs` (`#[cfg(test)]` module)

- [ ] **Step 1: Write the failing migration regression test**

Add this test beside the existing Rust database tests:

```rust
#[test]
fn migration_v2_reconciles_subjects_and_active_sessions() {
    let connection = Connection::open_in_memory().unwrap();
    connection.execute_batch(MIGRATION_0001).unwrap();
    connection.execute(
        "INSERT INTO profiles(id, name, is_active) VALUES ('p1', '默认档案', 1)",
        [],
    ).unwrap();
    connection.execute(
        "INSERT INTO question_banks(id, name, description) VALUES ('b1', 'Java Web 原始题库', '')",
        [],
    ).unwrap();
    connection.execute(
        "INSERT INTO quiz_sessions(id, profile_id, bank_id, mode, started_at) VALUES ('old', 'p1', 'b1', 'quiz', '2026-01-01 00:00:00'), ('new', 'p1', 'b1', 'quiz', '2026-01-02 00:00:00')",
        [],
    ).unwrap();

    connection.execute_batch(MIGRATION_0002).unwrap();

    let version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0)).unwrap();
    let subject_id: String = connection.query_row(
        "SELECT subject_id FROM question_banks WHERE id = 'b1'",
        [],
        |row| row.get(0),
    ).unwrap();
    let active: Vec<String> = {
        let mut statement = connection.prepare(
            "SELECT id FROM quiz_sessions WHERE profile_id = 'p1' AND status = 'active' ORDER BY id"
        ).unwrap();
        statement.query_map([], |row| row.get(0)).unwrap().collect::<Result<_, _>>().unwrap()
    };

    assert_eq!(version, 2);
    assert_eq!(subject_id, "subject-java");
    assert_eq!(active, vec!["new"]);
}
```

- [ ] **Step 2: Run the test and verify RED**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml migration_v2_reconciles_subjects_and_active_sessions
```

Expected: compilation fails because `MIGRATION_0002` does not exist.

- [ ] **Step 3: Add the migration SQL**

Create `0002_subjects_preferences_and_session_options.sql` with the approved schema:

```sql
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
```

- [ ] **Step 4: Run both migrations in order**

Add:

```rust
const MIGRATION_0002: &str = include_str!("../migrations/0002_subjects_preferences_and_session_options.sql");
```

Replace `Database::migrate` with a helper that applies both versions atomically:

```rust
fn migrate(&self) -> AppResult<()> {
    let version: i64 = self.connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version < 1 {
        self.apply_migration(MIGRATION_0001)?;
    }
    if version < 2 {
        self.apply_migration(MIGRATION_0002)?;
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
```

Change the seed bank insert so fresh databases also satisfy the subject invariant:

```rust
tx.execute(
    "INSERT INTO question_banks(id, name, description, subject_id) VALUES (?1, ?2, ?3, 'subject-java')",
    params![seed.bank.id, seed.bank.name, seed.bank.description],
)?;
```

- [ ] **Step 5: Verify GREEN and run the full Rust suite**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml
```

Expected: all existing tests plus the migration test pass; seeded audit remains 374 questions and 11 sources.

- [ ] **Step 6: Commit Task 1**

```powershell
git add src-tauri/migrations/0002_subjects_preferences_and_session_options.sql src-tauri/src/db.rs
git commit -m "feat(db): add subject and preference migration"
```

---

### Task 2: Extend Rust bootstrap and profile preferences

**Files:**
- Modify: `src-tauri/src/models.rs`
- Modify: `src-tauri/src/db.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`
- Test: `src-tauri/src/db.rs`

- [ ] **Step 1: Write the failing bootstrap contract test**

```rust
#[test]
fn bootstrap_exposes_subject_sources_and_profile_preferences() {
    let database = Database::in_memory().unwrap();
    let bootstrap = database.bootstrap().unwrap();

    assert_eq!(bootstrap.subjects.len(), 1);
    assert_eq!(bootstrap.subjects[0].id, "subject-java");
    assert_eq!(bootstrap.banks[0].subject_id, "subject-java");
    assert_eq!(bootstrap.sources.len(), 11);
    assert!(bootstrap.questions.iter().all(|question| !question.source_file_ids.is_empty()));
    assert!(bootstrap.preferences.stats_visible);
    assert_eq!(bootstrap.preferences.stats_ratio, 0.22);
    assert!(!bootstrap.preferences.shuffle_options);
}
```

Add a second isolation test:

```rust
#[test]
fn preferences_are_isolated_by_profile() {
    let mut database = Database::in_memory().unwrap();
    let first = database.bootstrap().unwrap().active_profile_id;
    let second = database.create_profile("第二档案").unwrap().id;
    database.save_preferences(SavePreferencesInput {
        profile_id: second.clone(),
        preferences: ProfilePreferencesDto { stats_visible: false, ..Default::default() },
    }).unwrap();

    assert!(database.load_preferences(&first).unwrap().stats_visible);
    assert!(!database.load_preferences(&second).unwrap().stats_visible);
}
```

- [ ] **Step 2: Run and verify RED**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml bootstrap_exposes_subject_sources_and_profile_preferences
cargo test --manifest-path src-tauri/Cargo.toml preferences_are_isolated_by_profile
```

Expected: compilation fails on missing DTO fields and methods.

- [ ] **Step 3: Add exact DTOs and inputs**

Add to `models.rs`:

```rust
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubjectDto {
    pub id: String,
    pub name: String,
    pub description: String,
    pub accent: String,
    pub sort_order: i64,
    pub question_count: i64,
    pub source_count: i64,
    pub bank_count: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceSummaryDto {
    pub id: String,
    pub original_name: String,
    pub source_type: String,
    pub question_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfilePreferencesDto {
    pub stats_visible: bool,
    pub stats_ratio: f64,
    pub shuffle_options: bool,
    pub option_labels: Vec<String>,
    pub key_bindings: serde_json::Value,
}

impl Default for ProfilePreferencesDto {
    fn default() -> Self {
        Self {
            stats_visible: true,
            stats_ratio: 0.22,
            shuffle_options: false,
            option_labels: (b'A'..=b'I').map(|value| (value as char).to_string()).collect(),
            key_bindings: serde_json::json!({}),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavePreferencesInput {
    pub profile_id: String,
    pub preferences: ProfilePreferencesDto,
}
```

Extend existing DTOs:

```rust
pub struct BankDto {
    pub id: String,
    pub subject_id: String,
    pub name: String,
    pub description: String,
    pub question_count: i64,
}

pub struct QuestionDto {
    pub id: String,
    pub legacy_id: String,
    pub bank_id: String,
    pub source: String,
    pub source_type: String,
    pub source_file_ids: Vec<String>,
    pub original_number: i64,
    pub question_type: String,
    pub type_label: String,
    pub score: Option<f64>,
    pub stem: String,
    pub options: Vec<QuestionOptionDto>,
    pub answer: String,
    pub answer_status: String,
    pub student_answer: String,
    pub analysis: String,
    pub progress: ProgressDto,
}

pub struct BootstrapDto {
    pub profiles: Vec<ProfileDto>,
    pub active_profile_id: String,
    pub subjects: Vec<SubjectDto>,
    pub banks: Vec<BankDto>,
    pub sources: Vec<SourceSummaryDto>,
    pub questions: Vec<QuestionDto>,
    pub preferences: ProfilePreferencesDto,
    pub active_session: Option<ActiveSessionDto>,
    pub stats: ProfileStatsDto,
    pub source_file_count: i64,
    pub duplicate_group_count: i64,
}
```

Define `ActiveSessionDto` and `ProfileStatsDto` with the exact fields consumed later:

```rust
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveSessionDto {
    pub id: String,
    pub bank_id: String,
    pub mode: String,
    pub current_position: i64,
    pub question_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileStatsDto {
    pub attempts: i64,
    pub correct: i64,
    pub wrong: i64,
    pub accuracy: Option<i64>,
    pub mastered: i64,
    pub weak: i64,
    pub mistakes: i64,
    pub due_reviews: i64,
}
```

- [ ] **Step 4: Implement the read queries**

Use grouped SQL, never derive source identity from labels:

```rust
fn list_subjects(&self) -> AppResult<Vec<SubjectDto>> {
    let mut statement = self.connection.prepare(
        "SELECT s.id, s.name, s.description, s.accent, s.sort_order,
                COUNT(DISTINCT q.id), COUNT(DISTINCT qo.source_file_id), COUNT(DISTINCT b.id)
         FROM subjects s
         LEFT JOIN question_banks b ON b.subject_id = s.id AND b.archived_at IS NULL
         LEFT JOIN questions q ON q.bank_id = b.id AND q.archived_at IS NULL
         LEFT JOIN question_origins qo ON qo.question_id = q.id
         WHERE s.archived_at IS NULL
         GROUP BY s.id ORDER BY s.sort_order, s.created_at"
    )?;
    let rows = statement.query_map([], |row| Ok(SubjectDto {
        id: row.get(0)?, name: row.get(1)?, description: row.get(2)?, accent: row.get(3)?,
        sort_order: row.get(4)?, question_count: row.get(5)?, source_count: row.get(6)?, bank_count: row.get(7)?,
    }))?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

fn list_sources(&self) -> AppResult<Vec<SourceSummaryDto>> {
    let mut statement = self.connection.prepare(
        "SELECT sf.id, sf.original_name, sf.source_type, COUNT(DISTINCT qo.question_id)
         FROM source_files sf LEFT JOIN question_origins qo ON qo.source_file_id = sf.id
         GROUP BY sf.id ORDER BY sf.created_at, sf.original_name"
    )?;
    let rows = statement.query_map([], |row| Ok(SourceSummaryDto {
        id: row.get(0)?, original_name: row.get(1)?, source_type: row.get(2)?, question_count: row.get(3)?,
    }))?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}
```

Change `list_banks` to select `b.subject_id`. Change `list_questions` to group origins and parse `json_group_array(DISTINCT qo.source_file_id)` into `Vec<String>`. Query `ProfileStatsDto` with aggregate attempts/progress, and return `accuracy: None` when `correct + wrong == 0`.

- [ ] **Step 5: Implement validated preference load/save**

Store the typed preference object under one row key so updates are atomic:

```rust
pub fn load_preferences(&self, profile_id: &str) -> AppResult<ProfilePreferencesDto> {
    let raw: Option<String> = self.connection.query_row(
        "SELECT value_json FROM profile_preferences WHERE profile_id = ?1 AND key = 'quizdesk.preferences.v1'",
        [profile_id],
        |row| row.get(0),
    ).optional()?;
    let parsed = raw.and_then(|value| serde_json::from_str::<ProfilePreferencesDto>(&value).ok()).unwrap_or_default();
    Ok(validate_preferences(parsed).unwrap_or_default())
}

pub fn save_preferences(&mut self, input: SavePreferencesInput) -> AppResult<ProfilePreferencesDto> {
    let preferences = validate_preferences(input.preferences)?;
    let value = serde_json::to_string(&preferences).map_err(AppError::Seed)?;
    self.connection.execute(
        "INSERT INTO profile_preferences(profile_id, key, value_json, updated_at)
         VALUES (?1, 'quizdesk.preferences.v1', ?2, CURRENT_TIMESTAMP)
         ON CONFLICT(profile_id, key) DO UPDATE SET value_json = excluded.value_json, updated_at = CURRENT_TIMESTAMP",
        params![input.profile_id, value],
    )?;
    Ok(preferences)
}

fn validate_preferences(value: ProfilePreferencesDto) -> AppResult<ProfilePreferencesDto> {
    if !(0.17..=0.34).contains(&value.stats_ratio) {
        return Err(AppError::Validation("统计面板比例必须在 0.17 到 0.34 之间".into()));
    }
    let normalized: std::collections::HashSet<String> = value.option_labels.iter()
        .map(|label| label.trim().to_lowercase())
        .collect();
    if value.option_labels.len() != 9 || normalized.len() != 9 || value.option_labels.iter().any(|label| label.trim().is_empty()) {
        return Err(AppError::Validation("选项标记必须提供 9 个非空值".into()));
    }
    if !value.key_bindings.is_object() {
        return Err(AppError::Validation("快捷键配置必须是动作到按键数组的对象".into()));
    }
    Ok(value)
}
```

- [ ] **Step 6: Wire bootstrap and the command**

Populate all new fields in `Database::bootstrap`. Add to `commands.rs`:

```rust
#[tauri::command]
pub fn save_preferences(
    input: SavePreferencesInput,
    state: State<'_, AppState>,
) -> Result<ProfilePreferencesDto, String> {
    with_database(state, |database| database.save_preferences(input))
}
```

Register `commands::save_preferences` in `lib.rs`.

- [ ] **Step 7: Verify and commit Task 2**

Run:

```powershell
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo test --manifest-path src-tauri/Cargo.toml
```

Expected: all Rust tests pass.

```powershell
git add src-tauri/src/models.rs src-tauri/src/db.rs src-tauri/src/commands.rs src-tauri/src/lib.rs
git commit -m "feat(core): expose subjects sources and profile preferences"
```

---

### Task 3: Persist active-session position and option presentation

**Files:**
- Modify: `src-tauri/src/models.rs`
- Modify: `src-tauri/src/db.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`
- Test: `src-tauri/src/db.rs`

- [ ] **Step 1: Write failing Rust tests for valid and invalid option orders**

Add tests that start with a real seeded choice question:

```rust
#[test]
fn session_persists_valid_option_order_and_position() {
    let mut database = Database::in_memory().unwrap();
    let bootstrap = database.bootstrap().unwrap();
    let question = bootstrap.questions.iter().find(|item| item.options.len() >= 4).unwrap();
    let mut reversed: Vec<String> = question.options.iter().map(|item| item.key.clone()).collect();
    reversed.reverse();

    let session = database.start_session(StartSessionInput {
        profile_id: bootstrap.active_profile_id.clone(),
        bank_id: question.bank_id.clone(),
        mode: "quiz".into(),
        replace_active: false,
        questions: vec![SessionQuestionInput { question_id: question.id.clone(), option_order: reversed.clone() }],
    }).unwrap();
    database.set_session_position(&session.id, &bootstrap.active_profile_id, 0).unwrap();
    let active = database.active_session(&bootstrap.active_profile_id).unwrap().unwrap();

    assert_eq!(active.questions[0].option_order, reversed);
    assert_eq!(active.current_position, 0);
}

#[test]
fn session_rejects_duplicate_or_foreign_option_keys() {
    let mut database = Database::in_memory().unwrap();
    let bootstrap = database.bootstrap().unwrap();
    let question = bootstrap.questions.iter().find(|item| item.options.len() >= 4).unwrap();
    let input = StartSessionInput {
        profile_id: bootstrap.active_profile_id,
        bank_id: question.bank_id.clone(),
        mode: "quiz".into(),
        replace_active: false,
        questions: vec![SessionQuestionInput {
            question_id: question.id.clone(),
            option_order: vec!["A".into(), "A".into(), "X".into()],
        }],
    };
    assert!(database.start_session(input).is_err());
}
```

- [ ] **Step 2: Run and verify RED**

Expected: missing `SessionQuestionInput`, `replace_active`, and position APIs.

- [ ] **Step 3: Replace the session contract**

In `models.rs`:

```rust
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionQuestionInput {
    pub question_id: String,
    pub option_order: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartSessionInput {
    pub profile_id: String,
    pub bank_id: String,
    pub mode: String,
    pub replace_active: bool,
    pub questions: Vec<SessionQuestionInput>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionQuestionDto {
    pub question_id: String,
    pub option_order: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveSessionDto {
    pub id: String,
    pub bank_id: String,
    pub mode: String,
    pub current_position: i64,
    pub questions: Vec<SessionQuestionDto>,
}
```

- [ ] **Step 4: Validate and persist each order transactionally**

Before inserting a session question, query the canonical keys ordered by position and require equality as sets and lengths:

```rust
fn validate_option_order(tx: &Transaction<'_>, question_id: &str, order: &[String]) -> AppResult<()> {
    let mut statement = tx.prepare(
        "SELECT option_key FROM question_options WHERE question_id = ?1 ORDER BY position"
    )?;
    let canonical = statement.query_map([question_id], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    let mut expected = canonical.clone();
    let mut actual = order.to_vec();
    expected.sort();
    actual.sort();
    if expected != actual || order.len() != canonical.len() {
        return Err(AppError::Validation(format!("题目 {question_id} 的选项显示顺序无效")));
    }
    Ok(())
}
```

If an active session exists and `replace_active` is false, return `Validation("当前档案存在未完成场次")`. If true, mark the old row abandoned inside the same transaction. Store `serde_json::to_string(&item.option_order)` in `session_questions.option_order_json`.

- [ ] **Step 5: Add active-session and position commands**

Implement:

```rust
pub fn set_session_position(&mut self, session_id: &str, profile_id: &str, position: i64) -> AppResult<()> {
    let changed = self.connection.execute(
        "UPDATE quiz_sessions SET current_position = ?1
         WHERE id = ?2 AND profile_id = ?3 AND status = 'active'
           AND ?1 >= 0 AND ?1 < (SELECT COUNT(*) FROM session_questions WHERE session_id = ?2)",
        params![position, session_id, profile_id],
    )?;
    if changed != 1 { return Err(AppError::Validation("场次位置无效".into())); }
    Ok(())
}
```

Expose `set_session_position` through a Tauri command with an input DTO. `active_session(profile_id)` must return ordered questions and parsed option orders.

- [ ] **Step 6: Verify and commit Task 3**

Run full Rust tests, then:

```powershell
git add src-tauri/src/models.rs src-tauri/src/db.rs src-tauri/src/commands.rs src-tauri/src/lib.rs
git commit -m "feat(session): persist option order and resume position"
```

---

### Task 4: Update TypeScript contracts and browser-service parity

**Files:**
- Modify: `src/types/app.ts`
- Create: `src/types/app.spec.ts`
- Modify: `src/services/appService.ts`
- Modify: `src/services/browserService.ts`

- [ ] **Step 1: Write failing Zod contract tests**

```typescript
import { describe, expect, it } from 'vitest'
import { bootstrapSchema, profilePreferencesSchema } from './app'

describe('application contracts', () => {
  it('rejects an unsafe stats ratio', () => {
    expect(() => profilePreferencesSchema.parse({
      statsVisible: true,
      statsRatio: 0.9,
      shuffleOptions: false,
      optionLabels: ['A','B','C','D','E','F','G','H','I'],
      keyBindings: {},
    })).toThrow()
  })

  it('requires stable source ids for every question', () => {
    const value = makeValidBootstrapFixture()
    value.questions[0].sourceFileIds = []
    expect(() => bootstrapSchema.parse(value)).toThrow()
  })
})
```

The fixture must contain one profile, subject, bank, source, question, default preferences, nullable active session, and stats; keep it local to the spec.

- [ ] **Step 2: Run and verify RED**

Run:

```powershell
npx vitest run src/types/app.spec.ts
```

Expected: imports are missing.

- [ ] **Step 3: Define the complete Zod contract**

Add schemas matching Rust exactly. The critical definitions are:

```typescript
export const keyChordSchema = z.string().min(1).max(80)
export const profilePreferencesSchema = z.object({
  statsVisible: z.boolean(),
  statsRatio: z.number().min(0.17).max(0.34),
  shuffleOptions: z.boolean(),
  optionLabels: z.array(z.string().trim().min(1).max(4)).length(9),
  keyBindings: z.record(z.string(), z.array(keyChordSchema)),
})
export const subjectSchema = z.object({
  id: z.string(), name: z.string(), description: z.string(), accent: z.string(), sortOrder: z.number().int(),
  questionCount: z.number().int().nonnegative(), sourceCount: z.number().int().nonnegative(), bankCount: z.number().int().nonnegative(),
})
export const sourceSummarySchema = z.object({
  id: z.string(), originalName: z.string(), sourceType: z.string(), questionCount: z.number().int().nonnegative(),
})
export const sessionQuestionSchema = z.object({ questionId: z.string(), optionOrder: z.array(z.string()) })
export const activeSessionSchema = z.object({
  id: z.string(), bankId: z.string(), mode: z.enum(['quiz','study','mistakes']), currentPosition: z.number().int().nonnegative(),
  questions: z.array(sessionQuestionSchema),
})
```

Extend bank/question/bootstrap schemas and export inferred types. Change `StartSessionInput` to use `questions: SessionQuestionInput[]` and `replaceActive: boolean`.

- [ ] **Step 4: Extend the service facade**

Add Zod parsing and methods:

```typescript
async savePreferences(input: SavePreferencesInput) {
  const value = isTauri()
    ? await invoke('save_preferences', { input })
    : await browserService.savePreferences(input)
  return profilePreferencesSchema.parse(value)
},
async setSessionPosition(sessionId: string, profileId: string, position: number) {
  const input = { sessionId, profileId, position }
  if (isTauri()) await invoke<void>('set_session_position', { input })
  else await browserService.setSessionPosition(input)
},
```

Do not expose raw `invoke` outside `appService.ts`.

- [ ] **Step 5: Upgrade browser preview state**

Change the localStorage key to `quizdesk-browser-preview-v2` and persist:

```typescript
interface BrowserState {
  profiles: Profile[]
  activeProfileId: string
  progress: Record<string, Progress>
  preferences: Record<string, ProfilePreferences>
  activeSessions: Record<string, ActiveSession>
  attempts: Record<string, BrowserAttempt>
}
```

Return one real `Java` subject, 11 source summaries, `sourceFileIds: [raw.sourceFileId]`, typed preferences, stats, and the current profile's active session. Validate option permutations before saving a browser session using the same pure helper introduced in Task 5; until Task 5 lands, keep the validator private and replace it in Task 5 without changing behavior.

- [ ] **Step 6: Verify and commit Task 4**

```powershell
npx vitest run src/types/app.spec.ts
npm run build
git add src/types/app.ts src/types/app.spec.ts src/services/appService.ts src/services/browserService.ts
git commit -m "feat(frontend): align app contracts with multi-subject core"
```

---

### Task 5: Implement pure multi-source filtering and option presentation

**Files:**
- Create: `src/features/quiz/questionFilter.ts`
- Create: `src/features/quiz/questionFilter.spec.ts`
- Create: `src/features/quiz/optionPresentation.ts`
- Create: `src/features/quiz/optionPresentation.spec.ts`
- Modify: `src/services/browserService.ts`

- [ ] **Step 1: Write failing multi-source filter tests**

Cover union of sources plus intersection with type/keyword:

```typescript
it('matches the union of selected sources inside one bank', () => {
  const result = filterQuestions(fixtures, {
    bankId: 'bank-java-web', sourceFileIds: ['source-1', 'source-2'], typeLabels: [], keyword: '', mode: 'quiz',
  })
  expect(result.map(({ id }) => id)).toEqual(['q1', 'q2', 'q12'])
})

it('returns no questions when no sources are selected', () => {
  expect(filterQuestions(fixtures, { ...baseCriteria, sourceFileIds: [] })).toEqual([])
})
```

- [ ] **Step 2: Write failing option-presentation tests**

```typescript
it('maps a shuffled display position back to the canonical option key', () => {
  const presentation = createOptionPresentation(['A','B','C','D'], true, () => 0)
  expect(validateOptionOrder(['A','B','C','D'], presentation)).toBe(true)
  expect(canonicalKeyAt(presentation, 0)).toBe('B')
})

it('keeps a provided session order stable', () => {
  expect(resolveOptionOrder(['A','B','C'], ['C','A','B'])).toEqual(['C','A','B'])
})

it('maps and sorts multiple displayed selections', () => {
  expect(canonicalAnswer(['C','A','B'], [0, 2])).toBe('BC')
})
```

- [ ] **Step 3: Run both specs and verify RED**

```powershell
npx vitest run src/features/quiz/questionFilter.spec.ts src/features/quiz/optionPresentation.spec.ts
```

- [ ] **Step 4: Implement `filterQuestions`**

```typescript
export interface QuizCriteria {
  bankId: string
  sourceFileIds: string[]
  typeLabels: string[]
  keyword: string
  mode: QuizMode
}

export function filterQuestions(questions: Question[], criteria: QuizCriteria) {
  const sources = new Set(criteria.sourceFileIds)
  const types = new Set(criteria.typeLabels)
  const needle = criteria.keyword.trim().toLocaleLowerCase()
  if (!sources.size) return []
  return questions.filter((question) => {
    if (question.bankId !== criteria.bankId) return false
    if (!question.sourceFileIds.some((id) => sources.has(id))) return false
    if (types.size && !types.has(question.typeLabel)) return false
    if (criteria.mode === 'mistakes' && question.progress.wrong === 0 && !['mistake','weak'].includes(question.progress.status)) return false
    const haystack = `${question.stem} ${question.options.map(({ content }) => content).join(' ')} ${question.source}`.toLocaleLowerCase()
    return !needle || haystack.includes(needle)
  })
}
```

- [ ] **Step 5: Implement safe presentation helpers**

```typescript
export function createOptionPresentation(keys: string[], shuffle: boolean, random = Math.random) {
  const order = [...keys]
  if (!shuffle) return order
  for (let index = order.length - 1; index > 0; index -= 1) {
    const target = Math.floor(random() * (index + 1))
    ;[order[index], order[target]] = [order[target]!, order[index]!]
  }
  return order
}

export function validateOptionOrder(canonical: string[], order: string[]) {
  return canonical.length === order.length && [...canonical].sort().join('\0') === [...order].sort().join('\0')
}

export function resolveOptionOrder(canonical: string[], saved: string[]) {
  if (!validateOptionOrder(canonical, saved)) throw new Error('场次中的选项顺序无效')
  return [...saved]
}

export function canonicalKeyAt(order: string[], displayIndex: number) {
  const key = order[displayIndex]
  if (!key) throw new Error('选项位置不存在')
  return key
}

export function canonicalAnswer(order: string[], displayIndexes: number[]) {
  return displayIndexes.map((index) => canonicalKeyAt(order, index)).sort().join('')
}
```

Use the exported validator in `browserService.startSession`.

- [ ] **Step 6: Verify and commit Task 5**

Run both specs and the full frontend suite, then commit:

```powershell
git add src/features/quiz src/services/browserService.ts
git commit -m "feat(quiz): add multi-source filters and safe option presentation"
```

---

### Task 6: Replace hard-coded keyboard handling with an action registry

**Files:**
- Create: `src/features/shortcuts/actionRegistry.ts`
- Create: `src/features/shortcuts/keybindingValidation.ts`
- Create: `src/features/shortcuts/keybindingValidation.spec.ts`
- Create: `src/features/shortcuts/keyboardDispatcher.ts`
- Create: `src/features/shortcuts/keyboardDispatcher.spec.ts`
- Remove after migration: `src/actions/keyboard.ts`, `src/actions/keyboard.spec.ts`

- [ ] **Step 1: Write failing conflict/context tests**

```typescript
it('allows the same key in mutually exclusive contexts', () => {
  const result = validateKeyBindings({ 'answer.option.3': ['C'], 'grade.correct': ['C'] })
  expect(result.conflicts).toEqual([])
})

it('rejects two actions that overlap while answering', () => {
  const result = validateKeyBindings({ 'quiz.stats.toggle': ['S'], 'answer.option.2': ['S'] })
  expect(result.conflicts).toContainEqual(expect.objectContaining({ chord: 'S' }))
})

it('does not dispatch while IME composition is active', () => {
  // install dispatcher, send isComposing Enter, assert action callback untouched
})
```

- [ ] **Step 2: Run and verify RED**

Expected: new modules are missing.

- [ ] **Step 3: Define stable actions and defaults**

`actionRegistry.ts` must export `ActionId`, `ActionContext`, definitions, and defaults. Use the exact defaults approved in the design:

```typescript
export type ActionContext = 'global' | 'quiz-answering' | 'quiz-revealed' | 'quiz-any' | 'overlay'
export type ActionId =
  | `answer.option.${1|2|3|4|5|6|7|8|9}`
  | 'quiz.primary' | 'quiz.next' | 'quiz.previous' | 'quiz.reveal'
  | 'grade.correct' | 'grade.wrong'
  | 'progress.mastered' | 'progress.weak' | 'progress.mistake'
  | 'quiz.stats.toggle' | 'quiz.composer.open' | 'search.focus' | 'commands.toggle'

export const defaultKeyBindings: Record<ActionId, string[]> = {
  'answer.option.1':['A','1'], 'answer.option.2':['B','2'], 'answer.option.3':['C','3'], 'answer.option.4':['D','4'],
  'answer.option.5':['5'], 'answer.option.6':['6'], 'answer.option.7':['7'], 'answer.option.8':['8'], 'answer.option.9':['9'],
  'quiz.primary':['Enter'], 'quiz.next':['J'], 'quiz.previous':['K'], 'quiz.reveal':['R'],
  'grade.correct':['C'], 'grade.wrong':['X'], 'progress.mastered':['M'], 'progress.weak':['W'], 'progress.mistake':['E'],
  'quiz.stats.toggle':['S'], 'quiz.composer.open':['F'], 'search.focus':['/'], 'commands.toggle':['Ctrl+K'],
}
```

Definitions must state contexts so `answer.option.3` and `grade.correct` do not conflict.

- [ ] **Step 4: Implement chord normalization and validation**

Normalize modifiers in `Ctrl+Alt+Shift+Meta+Key` order; reject `Alt+F4`, `Ctrl+W`, empty chords, duplicates, and overlaps in intersecting contexts. Always keep Escape as a fixed overlay-close fallback outside saved bindings.

- [ ] **Step 5: Implement IME-safe dispatcher**

The dispatcher receives `getContext()` and `dispatch(actionId)`. It ignores editable targets except the explicit fill-answer Enter path, ignores composition/keyCode 229, closes the top overlay on Escape, and calls exactly one highest-specificity matching action.

- [ ] **Step 6: Verify replacement behavior and commit**

Run the new specs plus the old keyboard spec before deleting it; once equivalent behaviors pass, delete the old files and commit:

```powershell
git add src/features/shortcuts src/actions
git commit -m "refactor(keyboard): dispatch configurable action ids"
```

---

### Task 7: Add router shell, workspace/preferences stores, and multi-subject views

**Files:**
- Modify: `src/main.ts`
- Replace: `src/App.vue`
- Create: `src/app/router.ts`
- Create: `src/app/AppShell.vue`
- Create: `src/stores/workspace.ts`
- Create: `src/stores/preferences.ts`
- Create: `src/views/SubjectsView.vue`
- Create: `src/views/SubjectDetailView.vue`
- Create: `src/features/subjects/SubjectCard.vue`
- Create: `src/styles/tokens.css`
- Create: `src/styles/shell.css`
- Modify: `src/style.css`
- Test: `tests/e2e/subjects-and-composer.spec.ts`

- [ ] **Step 1: Write the failing routed-home E2E test**

```typescript
test('opens the subject home and enters Java', async ({ page }) => {
  await page.goto('/')
  await expect(page.getByRole('heading', { name: '选择今天要学习的学科' })).toBeVisible()
  const java = page.getByRole('button', { name: /Java.*374.*11/s })
  await expect(java).toBeVisible()
  await java.click()
  await expect(page).toHaveURL(/\/subjects\/subject-java/)
  await expect(page.getByRole('heading', { name: 'Java' })).toBeVisible()
  await expect(page.getByText('Java Web 原始题库')).toBeVisible()
})
```

- [ ] **Step 2: Run and verify RED**

Expected: current page is the old quiz shell; heading is absent.

- [ ] **Step 3: Create router and thin root**

Routes:

```typescript
export const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: '/', redirect: '/subjects' },
    { path: '/subjects', component: () => import('../views/SubjectsView.vue') },
    { path: '/subjects/:subjectId', component: () => import('../views/SubjectDetailView.vue') },
    { path: '/quiz/:sessionId', component: () => import('../views/QuizView.vue') },
    { path: '/settings/shortcuts', component: () => import('../views/ShortcutSettingsView.vue') },
  ],
})
```

Install router in `main.ts`. `App.vue` initializes `workspaceStore`, shows the existing loading/error recovery states, then renders `<AppShell><RouterView /></AppShell>`.

- [ ] **Step 4: Implement focused Pinia stores**

`workspace.ts` owns bootstrap entities, profile activation, active session, and derived maps. `preferences.ts` owns a draft and persisted profile preferences, uses a 150 ms trailing debounce for splitter changes, and flushes before profile switch/unmount. `quiz.ts` retains only quiz/session state and consumes workspace/preference data through public methods.

- [ ] **Step 5: Build the approved subject UI**

Implement the approved multi-subject grid and detail page with real counts only. `SubjectCard.vue` receives one `Subject`; it must not query stores. Use restrained accent only on the monogram/edge. On the current data, render one Java card and a “新建学科” control; tests may inject additional subjects to verify wrapping.

- [ ] **Step 6: Verify and commit Task 7**

```powershell
npm run build
npx playwright test tests/e2e/subjects-and-composer.spec.ts --grep "opens the subject home"
git add src tests/e2e/subjects-and-composer.spec.ts
git commit -m "feat(ui): add multi-subject application shell"
```

---

### Task 8: Build the multi-source quiz composer drawer

**Files:**
- Create: `src/features/quiz/QuizComposerDrawer.vue`
- Modify: `src/stores/quiz.ts`
- Modify: `src/views/SubjectDetailView.vue`
- Modify: `tests/e2e/subjects-and-composer.spec.ts`

- [ ] **Step 1: Add a failing E2E test for two sources**

```typescript
test('starts a group from two selected sources', async ({ page }) => {
  await page.goto('/#/subjects/subject-java')
  await page.getByRole('button', { name: /自定义组题/ }).click()
  const drawer = page.getByRole('dialog', { name: '自定义组题' })
  await drawer.getByRole('button', { name: '清空来源' }).click()
  await drawer.getByRole('checkbox', { name: /线上测试1/ }).check()
  await drawer.getByRole('checkbox', { name: /线上测试2/ }).check()
  await expect(drawer.getByText('已选择 2 个来源')).toBeVisible()
  await drawer.getByRole('button', { name: /开始本组/ }).click()
  await expect(page).toHaveURL(/\/quiz\//)
  await expect(page.getByText(/线上测试1.*线上测试2/)).toBeVisible()
})
```

Use exact source labels from the seed after inspecting them; do not weaken locators to arbitrary first/second checkboxes.

- [ ] **Step 2: Run and verify RED**

Expected: composer button/dialog absent.

- [ ] **Step 3: Implement drawer state and validation**

The component props are `bankId`, `open`, `sources`, and `questions`; emits are `close` and `start(criteria)`. Local state includes selected source IDs, selected type labels, mode, keyword, draw count, random question order, and shuffle options. Clear means an empty set and disables start with “至少选择一个来源”. Select all only selects sources actually present in the current bank.

- [ ] **Step 4: Start a session through pure domain helpers**

In `quizStore.startQuiz(criteria)`, call `filterQuestions`, apply question shuffle/count, create one `SessionQuestionInput` per question using `createOptionPresentation`, and call `appService.startSession`. If the backend reports an active session, surface a confirmation dialog; retry once with `replaceActive: true` only after confirmation.

- [ ] **Step 5: Verify keyboard/focus behavior**

Opening via action ID moves focus to the drawer heading, Tab stays inside, Escape closes and restores focus to the trigger, and quiz hotkeys do not penetrate the drawer.

- [ ] **Step 6: Verify and commit Task 8**

Run filter unit tests, the new E2E, and build. Commit:

```powershell
git add src/features/quiz/QuizComposerDrawer.vue src/stores/quiz.ts src/views/SubjectDetailView.vue tests/e2e/subjects-and-composer.spec.ts
git commit -m "feat(quiz): add multi-source composer drawer"
```

---

### Task 9: Build the focus canvas, adjustable Learning Pulse, and session report

**Files:**
- Create: `src/views/QuizView.vue`
- Create: `src/features/quiz/QuestionCanvas.vue`
- Create: `src/features/quiz/OptionList.vue`
- Create: `src/features/quiz/LearningPulsePane.vue`
- Create: `src/features/quiz/ResizableSplitPane.vue`
- Create: `src/features/quiz/ResizableSplitPane.spec.ts`
- Create: `src/features/quiz/SessionReport.vue`
- Modify: `src/stores/quiz.ts`
- Create: `src/styles/quiz.css`
- Replace: `tests/e2e/keyboard-quiz.spec.ts`

- [ ] **Step 1: Extract and test ratio logic before the component**

```typescript
export function clampStatsRatio(value: number) {
  return Math.min(0.34, Math.max(0.17, value))
}
```

Test 0.1 → 0.17, 0.22 → 0.22, 0.5 → 0.34. Run and observe the missing-function failure first.

- [ ] **Step 2: Write the failing keyboard-only E2E**

The test must navigate from subject home, open composer with the registered default `F`, start with Enter, answer one choice with its displayed shortcut, toggle stats with `S`, reveal/mark/navigate, and complete the group without mouse input. It must assert no page errors.

- [ ] **Step 3: Implement `ResizableSplitPane.vue`**

Props: `ratio`, `visible`; emits: `update:ratio`, `update:visible`. Use pointer capture, `role="separator"`, ArrowLeft/ArrowRight 0.01 steps, Home/End bounds, double-click 0.22, and preserve ratio when hidden. Below 1100 px, render statistics as an overlay drawer rather than shrinking the question canvas.

- [ ] **Step 4: Implement question/presentation components**

`OptionList.vue` receives canonical options, saved `optionOrder`, option labels, selected canonical keys, revealed state, and emits canonical keys only. It resolves display order without mutating the question. `QuestionCanvas.vue` owns no backend calls; it emits `select`, `submit`, `reveal`, `next`, `previous`, and status actions.

- [ ] **Step 5: Implement real Learning Pulse selectors**

Derive:

- session accuracy from graded attempts, rendering `—` when zero graded attempts;
- current session consecutive-correct count;
- subject due-review count from bootstrap stats;
- recent ten session results;
- selected bank mastery distribution from question progress;
- current question attempts, consecutive correct, and last reviewed time.

If `lastReviewedAt` is not yet present in the frontend progress DTO, add it in Rust/Zod in this task with a failing contract test first.

- [ ] **Step 6: Persist navigation and preferences**

After a successful navigation change, call `setSessionPosition`. Preference store updates `statsVisible` immediately and debounces `statsRatio`; it flushes on app unload and profile switch.

- [ ] **Step 7: Implement the report and verify**

Reuse the existing report fields but present them in the new routed workspace. Run the ratio unit spec, keyboard E2E, full Vitest, and build.

- [ ] **Step 8: Commit Task 9**

```powershell
git add src/views/QuizView.vue src/features/quiz src/stores/quiz.ts src/styles/quiz.css tests/e2e/keyboard-quiz.spec.ts
git commit -m "feat(ui): build adjustable focus quiz workspace"
```

---

### Task 10: Add profile-specific shortcut and option-label settings

**Files:**
- Create: `src/views/ShortcutSettingsView.vue`
- Create: `src/features/shortcuts/ShortcutRecorder.vue`
- Create: `src/features/shortcuts/ShortcutRecorder.spec.ts`
- Modify: `src/stores/preferences.ts`
- Modify: `src/app/AppShell.vue`
- Create: `tests/e2e/preferences-and-shuffle.spec.ts`

- [ ] **Step 1: Write failing recorder and E2E tests**

Component test: recording `Shift+J` produces normalized `Shift+J`; IME events are ignored; Escape cancels recording. E2E: change option position 1 from `A` to `Q`, change reveal from `R` to `V`, save, start a quiz, and verify Q selects the first displayed option while V reveals.

- [ ] **Step 2: Run and verify RED**

Expected: settings route is currently unresolved/empty and recorder missing.

- [ ] **Step 3: Implement settings sections**

Render three explicit sections:

1. “选项标记” with presets A–I, 1–9, and nine custom inputs.
2. “选项顺序” with the profile default shuffle toggle and explanatory text that judging uses canonical identities.
3. “快捷键” grouped by answer, navigation, grading, progress, and application actions.

The save button stays disabled while `validateKeyBindings` reports conflicts or labels are duplicate/empty. Display both conflicting action names next to the chord. Include restore defaults with confirmation.

- [ ] **Step 4: Implement recorder and save flow**

Recorder captures one chord, normalizes it, blocks reserved OS combinations, and emits `record` or `cancel`. Preferences store sends the whole typed object through `appService.savePreferences`; only a successful parsed response replaces persisted state.

- [ ] **Step 5: Verify profile isolation**

Extend E2E: create/switch to a second profile, verify default bindings, switch back, verify custom bindings return. This must run against browser preview state and have a matching Rust unit test from Task 2.

- [ ] **Step 6: Verify and commit Task 10**

```powershell
npx vitest run src/features/shortcuts
npx playwright test tests/e2e/preferences-and-shuffle.spec.ts
npm run build
git add src/views/ShortcutSettingsView.vue src/features/shortcuts src/stores/preferences.ts src/app/AppShell.vue tests/e2e/preferences-and-shuffle.spec.ts
git commit -m "feat(settings): add profile keybinding customization"
```

---

### Task 11: Prove option shuffle safety, visual quality, and desktop build

**Files:**
- Modify: `tests/e2e/preferences-and-shuffle.spec.ts`
- Modify: `README.md`
- Modify only if failures expose defects: files changed in Tasks 1–10

- [ ] **Step 1: Add the final shuffle recovery E2E before any fixes**

Start a one-question choice session with option shuffling on. Record the visible option texts and labels, answer the option whose canonical answer is known from the seed, navigate/reload, resume the active session, and assert the same visible order. Complete the answer and assert the correct result. The test must choose by visible content, not assume A/B location.

- [ ] **Step 2: Run the test and verify it catches missing behavior**

If all implementation already satisfies it, temporarily reverse the saved order mapping in the browser service and confirm the test fails, then restore the correct code. This supplies the required red-green evidence for an end-to-end regression added after lower-level implementation.

- [ ] **Step 3: Run all fresh verification commands**

```powershell
npm test
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo test --manifest-path src-tauri/Cargo.toml
npm run test:e2e
npm run check
```

Expected: zero failures and zero TypeScript/Rust build errors.

- [ ] **Step 4: Run a real browser visual/interaction pass**

At 1440×900 and 1100×760 verify:

- multi-subject cards wrap without horizontal scroll;
- Java real counts remain 374/11/1;
- composer lists exact source names and two-source selection works;
- focus canvas defaults near 78/22;
- separator drag, Arrow keys, double-click, S toggle, and overlay fallback work;
- no clipped stems/options and no console errors.

Save screenshots under `output/redesign/` (ignored by Git) for local review.

- [ ] **Step 5: Build the Windows package**

```powershell
npm run tauri -- build
```

Expected: NSIS installer and executable are created under `src-tauri/target/release/bundle/`.

- [ ] **Step 6: Update README and commit final verification**

Document start commands, subject navigation, composer behavior, keybinding settings, shuffle semantics, local data directory, and verification commands. Then:

```powershell
git add README.md tests/e2e
git commit -m "test: verify multi-subject keyboard-first redesign"
```

- [ ] **Step 7: Invoke branch-finishing workflow**

Use `superpowers:verification-before-completion`, then `superpowers:finishing-a-development-branch`. Do not claim completion, merge, or push until the fresh outputs from Step 3 and the Windows package build have been read and confirmed.

---

## Plan self-review

- Spec coverage: all approved requirements map to Tasks 1–11; later import/management/backup work remains explicitly out of scope.
- Placeholder scan: no implementation step delegates a decision to the implementer; component contracts, persisted keys, default chords, routes, schema changes, and error rules are explicit.
- Type consistency: `sourceFileIds`, `SessionQuestionInput`, `optionOrder`, `ProfilePreferences`, `statsRatio`, and stable `ActionId` names are consistent across Rust, Zod, services, stores, and tests.
- Safety: original option keys remain canonical; both frontend and Rust validate full permutations; session position and order are persisted before recovery claims.
