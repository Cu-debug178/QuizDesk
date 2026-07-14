---
title: 'Keyboard-first local quiz foundation'
type: 'feature'
created: '2026-07-14'
status: 'done'
baseline_commit: 'NO_VCS'
context:
  - 'F:/我的/homework/javaWeb/question-bank.js'
  - 'F:/我的/homework/javaWeb/tools/extract_question_bank.py'
---

<frozen-after-approval reason="human-owned intent - do not modify unless human renegotiates">

## Intent

**Problem:** The existing Java Web quiz is a single offline HTML file whose question data and learning progress cannot support durable desktop use, multiple local profiles, future imports, or an Android build.

**Approach:** Create a new Tauri 2 application with a Vue 3/TypeScript keyboard-first UI, a Rust application core, and SQLite persistence. Preserve the original files, migrate all 374 questions with provenance, and deliver one usable local quiz flow before adding broader import and management features.

## Boundaries & Constraints

**Always:** Keep all user data local; leave `javaWeb` unchanged; expose application operations through stable action IDs shared by buttons and keyboard shortcuts; store sessions and individual attempts; preserve official, unverified student-marked, and missing answer provenance; keep the Rust/SQLite core portable to Tauri Android.

**Ask First:** Publishing to a Git remote, deleting or moving original files, introducing a cloud service, or changing the agreed Rust-core architecture.

**Never:** Add features to `interactive-quiz.html`; treat source `studentAnswer` values as new-profile attempts; silently fill missing official answers; auto-merge duplicate questions; make FastAPI/Python the runtime application backend.

## I/O & Edge-Case Matrix

| Scenario | Input / State | Expected Output / Behavior | Error Handling |
|----------|--------------|---------------------------|----------------|
| First launch | Empty app data directory | Schema is created, source snapshot is imported once, default bank/profile exist, and 374 questions are available | Transaction rolls back and reports an actionable initialization error |
| Repeated launch | Existing initialized database | No source files or questions are duplicated | Schema version and seed manifest are checked |
| Keyboard choice | Choice question and `A-D` or `1-4` | Answer is selected, graded, persisted, and correct answers advance | Inapplicable or modified keys are ignored |
| Fill answer | Focused fill input with active IME | Composition Enter does not submit; normal Enter grades once | Empty submission remains on the question |
| Missing official answer | Online Test 2 PDF question 25 | Answer is shown as requiring review and supports manual grading | No automatic correctness claim is made |

</frozen-after-approval>

## Code Map

- `src/` -- Vue pages, stores, action registry, components, and generated styles.
- `src-tauri/src/` -- Tauri commands, SQLite repository, quiz service, and seed importer.
- `src-tauri/migrations/` -- forward-only SQLite migrations.
- `src-tauri/resources/legacy-question-bank.json` -- immutable normalized seed payload generated from the legacy bank.
- `scripts/prepare-legacy-seed.mjs` -- deterministic conversion and audit of the legacy JavaScript bank.
- `tests/e2e/` -- keyboard-only browser workflow tests.

## Tasks & Acceptance

**Execution:**
- [x] `package.json`, `src-tauri/` -- scaffold Vue/Vite/Tauri and reproducible development commands.
- [x] `src-tauri/migrations/`, `src-tauri/src/db.rs` -- create the core schema with constraints, indexes, WAL, and transactional initialization.
- [x] `scripts/prepare-legacy-seed.mjs`, `src-tauri/src/db.rs` -- generate and idempotently import the 374-question legacy seed with provenance and audit counts.
- [x] `src/stores/`, `src/services/`, `src/actions/` -- provide typed app state, Tauri transport, and context-aware keyboard actions.
- [x] `src/App.vue`, `src/style.css` -- implement profile selection, bank summary, filters, quiz flow, manual grading, and persisted progress.
- [x] `src-tauri/src/**/tests`, `src/**/*.spec.ts`, `tests/e2e/` -- cover database, grading, IME, keyboard, and seed edge cases.

**Acceptance Criteria:**
- Given a clean data directory, when the application starts, then exactly 374 questions, one default bank, and one default profile are available.
- Given a restarted application, when initialization runs again, then question, source, profile, and attempt counts do not increase.
- Given no mouse input, when a user filters a bank and answers choice, judge, and fill questions, then the session can be completed and its attempts persist.
- Given two profiles, when each answers the same question, then progress and attempts remain independent.
- Given the legacy source directory, when tests and seed generation run, then its contents remain byte-for-byte unchanged.

## Spec Change Log

## Design Notes

Python remains an optional Windows-only import worker. It may emit progress and canonical JSON, but Rust validates that payload and owns all writes to the application database. Low-frequency operations are reachable through a command palette so complete keyboard coverage does not require conflicting global single-letter bindings.

## Verification

**Commands:**
- `npm run check` -- TypeScript, Vue, and Rust checks pass.
- `npm test` -- frontend and Rust unit tests pass.
- `npm run build` -- production frontend build succeeds.
- `npm run test:e2e` -- keyboard-only Chromium workflow passes.
- `npm run tauri build -- --debug` -- Windows desktop bundle compiles after the toolchain is available.

## Suggested Review Order

**Application boundary**

- Tauri entry point owns local paths, SQLite startup, state, and IPC commands.
  [`lib.rs:12`](../../src-tauri/src/lib.rs#L12)

- Database initialization applies migration, seed audit, and source recovery before serving UI.
  [`db.rs:39`](../../src-tauri/src/db.rs#L39)

**Persistence and sessions**

- Initial schema captures profiles, provenance, sessions, attempts, progress, tags, and import jobs.
  [`0001_initial.sql:1`](../../src-tauri/migrations/0001_initial.sql#L1)

- Seed path is transactional, idempotent, and validates all 374 questions on restart.
  [`db.rs:82`](../../src-tauri/src/db.rs#L82)

- Session completion produces persisted statistics instead of leaving active sessions orphaned.
  [`db.rs:308`](../../src-tauri/src/db.rs#L308)

- Bundled source files are restored and SHA-256 checked in local app data.
  [`db.rs:427`](../../src-tauri/src/db.rs#L427)

**Keyboard workflow**

- Pinia serializes quiz sessions and guards delayed automatic navigation.
  [`quiz.ts:77`](../../src/stores/quiz.ts#L77)

- Context-aware shortcuts isolate IME, inputs, overlays, grading, and navigation.
  [`keyboard.ts:5`](../../src/actions/keyboard.ts#L5)

- Completion report closes the keyboard-only practice loop with actionable results.
  [`App.vue:165`](../../src/App.vue#L165)

**Migration and verification**

- Deterministic seed generator audits counts, provenance, hashes, and duplicate candidates.
  [`prepare-legacy-seed.mjs:6`](../../scripts/prepare-legacy-seed.mjs#L6)

- Rust regression covers idempotency, grading, manual override, report, and profile isolation.
  [`db.rs:734`](../../src-tauri/src/db.rs#L734)

- Playwright verifies the core workflow using keyboard input only.
  [`keyboard-quiz.spec.ts:9`](../../tests/e2e/keyboard-quiz.spec.ts#L9)
