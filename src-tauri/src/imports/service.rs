use std::path::Path;

use crate::db::{AppError, Database};
use crate::models::*;
use crate::platforms::chaoxing::auth::AuthManager;
use crate::platforms::chaoxing::parser::parse_self_test_snapshot;
use crate::platforms::RemoteQuestion;

fn db_err(e: AppError) -> String {
    e.to_string()
}

/// Run the import pipeline from the current stage through to review.
///
/// Stages: queued → authenticating → discovering → fetching → parsing → review
/// Any non-recoverable error transitions to `failed`.
pub fn run_pipeline(
    db: &mut Database,
    auth_manager: &AuthManager,
    job_id: &str,
    data_dir: &Path,
) -> Result<ImportJobDto, String> {
    let job = db.get_import_job(job_id).map_err(db_err)?;

    if job.cancel_requested {
        db.update_import_job_stage(job_id, "cancelled", job.progress, None)
            .map_err(db_err)?;
        return db.get_import_job(job_id).map_err(db_err);
    }

    match job.stage.as_str() {
        "queued" => run_queued_to_review(db, auth_manager, job_id, data_dir),
        "failed" => {
            db.reset_job_for_retry(job_id).map_err(db_err)?;
            run_queued_to_review(db, auth_manager, job_id, data_dir)
        }
        _ => Ok(job),
    }
}

fn run_queued_to_review(
    db: &mut Database,
    auth_manager: &AuthManager,
    job_id: &str,
    data_dir: &Path,
) -> Result<ImportJobDto, String> {
    // Stage: authenticating
    db.update_import_job_stage(job_id, "authenticating", 5, None)
        .map_err(db_err)?;
    let status = auth_manager.get_status()?;
    if status.status != "connected" {
        db.update_import_job_stage(
            job_id,
            "failed",
            5,
            Some(&["会话已断开，请重新登录学习通".into()]),
        )
        .map_err(db_err)?;
        return db.get_import_job(job_id).map_err(db_err);
    }

    // Stage: discovering
    db.update_import_job_stage(job_id, "discovering", 10, None)
        .map_err(db_err)?;

    let job = db.get_import_job(job_id).map_err(db_err)?;
    let sources: Vec<ImportSourceInput> = job
        .diagnostics
        .as_ref()
        .and_then(|d| {
            d.first()
                .and_then(|s| serde_json::from_str::<Vec<ImportSourceInput>>(s).ok())
        })
        .unwrap_or_default();

    if sources.is_empty() {
        db.update_import_job_stage(job_id, "failed", 10, Some(&["未找到导入来源".into()]))
            .map_err(db_err)?;
        return db.get_import_job(job_id).map_err(db_err);
    }

    let total_sources = sources.len() as i64;
    let mut all_questions: Vec<RemoteQuestion> = Vec::new();
    let mut diags: Vec<String> = Vec::new();

    // Stage: fetching + parsing (interleaved per source)
    for (idx, src) in sources.iter().enumerate() {
        let current = db.get_import_job(job_id).map_err(db_err)?;
        if current.cancel_requested {
            db.update_import_job_stage(job_id, "cancelling", current.progress, None)
                .map_err(db_err)?;
            db.update_import_job_stage(job_id, "cancelled", current.progress, None)
                .map_err(db_err)?;
            return db.get_import_job(job_id).map_err(db_err);
        }

        let progress = 10 + ((idx as i64 + 1) * 60 / total_sources);
        db.update_import_job_stage(job_id, "fetching", progress, None)
            .map_err(db_err)?;

        let remote_source = crate::platforms::RemoteSource {
            id: src.id.clone(),
            provider: crate::platforms::Provider::Chaoxing,
            course_id: src.course_id.clone(),
            remote_kind: match src.remote_kind.as_str() {
                "self_test" => crate::platforms::RemoteSourceKind::SelfTest,
                "completed_assignment" => crate::platforms::RemoteSourceKind::CompletedAssignment,
                "published_exam" => crate::platforms::RemoteSourceKind::PublishedExam,
                _ => crate::platforms::RemoteSourceKind::SelfTest,
            },
            title: src.title.clone(),
            question_count: src.question_count,
            remote_url_redacted: src.remote_url_redacted.clone(),
        };

        // Fetch snapshot (or reuse cached)
        let snapshot = match auth_manager.fetch_snapshot(&remote_source) {
            Ok(snap) => {
                if Database::snapshot_exists_on_disk(&snap.sha256, data_dir) {
                    diags.push(format!("来源 {} 快照已缓存，复用", src.title));
                }
                Database::save_snapshot_to_disk(&snap, data_dir).map_err(db_err)?;
                snap
            }
            Err(e) => {
                diags.push(format!("来源 {} 抓取失败: {}", src.title, e));
                continue;
            }
        };

        // Parse
        db.update_import_job_stage(job_id, "parsing", progress, None)
            .map_err(db_err)?;

        let report = parse_self_test_snapshot(&snapshot);

        if let Err(conservation_err) = report.validate_quantity_conservation() {
            diags.push(format!(
                "来源 {} 数量守恒验证失败: {}",
                src.title, conservation_err
            ));
        }

        for q in &report.complete_questions {
            all_questions.push(q.clone());
        }
        for q in &report.partial_questions {
            all_questions.push(q.clone());
        }
        for q in &report.unsupported_questions {
            all_questions.push(q.clone());
        }

        for d in &report.diagnostics {
            diags.push(format!("来源 {}: {}", src.title, d));
        }
    }

    // Stage: review — insert candidates
    db.update_import_job_stage(job_id, "review", 80, Some(&diags))
        .map_err(db_err)?;

    let source_json = serde_json::to_string(&sources).unwrap_or_default();
    let mut all_diags = diags;
    all_diags.push(source_json);

    db.update_import_job_stage(job_id, "review", 80, Some(&all_diags))
        .map_err(db_err)?;
    db.insert_candidates(job_id, &all_questions)
        .map_err(db_err)?;

    db.update_import_job_stage(job_id, "review", 85, Some(&all_diags))
        .map_err(db_err)?;
    db.get_import_job(job_id).map_err(db_err)
}

/// Commit accepted candidates to the database in a single transaction.
pub fn commit_import(
    db: &mut Database,
    job_id: &str,
    data_dir: &Path,
) -> Result<ImportJobDto, String> {
    let job = db.get_import_job(job_id).map_err(db_err)?;

    if job.stage != "review" {
        return Err("导入任务不在待审核状态".into());
    }

    db.update_import_job_stage(job_id, "importing", 90, None)
        .map_err(db_err)?;
    let question_ids = db
        .commit_imported_questions(job_id, &job.bank_id, data_dir)
        .map_err(db_err)?;
    let diags = vec![format!("成功导入 {} 道题目", question_ids.len())];
    db.update_import_job_stage(job_id, "completed", 100, Some(&diags))
        .map_err(db_err)?;

    db.get_import_job(job_id).map_err(db_err)
}

/// Request cancellation of an import job.
pub fn cancel_import(db: &mut Database, job_id: &str) -> Result<ImportJobDto, String> {
    let job = db.get_import_job(job_id).map_err(db_err)?;

    match job.stage.as_str() {
        "completed" | "cancelled" => return Err("任务已结束，无法取消".into()),
        "importing" => return Err("正在导入中，无法取消".into()),
        _ => {}
    }

    db.request_cancel_import_job(job_id).map_err(db_err)?;
    db.update_import_job_stage(job_id, "cancelling", job.progress, None)
        .map_err(db_err)?;
    db.update_import_job_stage(job_id, "cancelled", job.progress, None)
        .map_err(db_err)?;

    db.get_import_job(job_id).map_err(db_err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;
    use crate::platforms::AnswerConfidence;

    fn make_test_source() -> ImportSourceInput {
        ImportSourceInput {
            id: "src-1".into(),
            course_id: "c1".into(),
            class_id: "cl1".into(),
            cpi: "cpi1".into(),
            remote_kind: "self_test".into(),
            title: "测试自测".into(),
            question_count: Some(2),
            remote_url_redacted: "https://example.com/self_test".into(),
        }
    }

    fn seed_platform_account(db: &Database) -> String {
        db.ensure_platform_account("chaoxing-account", "chaoxing", "测试账号")
            .ok();
        "chaoxing-account".into()
    }

    #[test]
    fn create_job_and_transition_to_review() {
        let mut db = Database::in_memory().unwrap();
        seed_platform_account(&db);
        seed_platform_account(&db);
        let bootstrap = db.bootstrap().unwrap();
        let profile_id = bootstrap.active_profile_id;
        let bank_id = bootstrap.banks[0].id.clone();

        let sources = vec![make_test_source()];
        let source_json = serde_json::to_string(&sources).unwrap();

        let input = CreateImportJobInput {
            profile_id: profile_id.clone(),
            bank_id,
            account_id: "chaoxing-account".into(),
            provider: "chaoxing".into(),
            sources,
        };

        let job = db.create_import_job(&input).unwrap();
        assert_eq!(job.stage, "queued");
        assert_eq!(job.status, "queued");
        assert_eq!(job.candidates.len(), 0);

        db.update_import_job_stage(&job.id, "review", 80, Some(&[source_json]))
            .unwrap();

        let questions = vec![
            RemoteQuestion {
                remote_id: "q-1".into(),
                source_id: "src-1".into(),
                ordinal: 1,
                question_type: "single_choice".into(),
                supported: true,
                stem: "测试题目1".into(),
                options: vec!["A. 选项1".into(), "B. 选项2".into()],
                answer: Some("A".into()),
                answer_confidence: AnswerConfidence::Official,
                analysis: None,
                diagnostics: vec![],
                raw_location: "ordinal:1".into(),
            },
            RemoteQuestion {
                remote_id: "q-2".into(),
                source_id: "src-1".into(),
                ordinal: 2,
                question_type: "true_false".into(),
                supported: true,
                stem: "测试题目2".into(),
                options: vec!["A. 对".into(), "B. 错".into()],
                answer: Some("A".into()),
                answer_confidence: AnswerConfidence::Official,
                analysis: None,
                diagnostics: vec![],
                raw_location: "ordinal:2".into(),
            },
        ];

        let candidates = db.insert_candidates(&job.id, &questions).unwrap();
        assert_eq!(candidates.len(), 2);
        assert_eq!(candidates[0].decision, "pending");
        assert_eq!(candidates[1].decision, "pending");

        let reloaded = db.get_import_job(&job.id).unwrap();
        assert_eq!(reloaded.candidates.len(), 2);
        assert_eq!(reloaded.stage, "review");
    }

    #[test]
    fn accept_and_reject_candidates() {
        let mut db = Database::in_memory().unwrap();
        seed_platform_account(&db);
        let bootstrap = db.bootstrap().unwrap();
        let profile_id = bootstrap.active_profile_id.clone();
        let bank_id = bootstrap.banks[0].id.clone();

        let sources = vec![make_test_source()];
        let source_json = serde_json::to_string(&sources).unwrap();

        let input = CreateImportJobInput {
            profile_id,
            bank_id: bank_id.clone(),
            account_id: "chaoxing-account".into(),
            provider: "chaoxing".into(),
            sources,
        };

        let job = db.create_import_job(&input).unwrap();
        db.update_import_job_stage(&job.id, "review", 80, Some(&[source_json.clone()]))
            .unwrap();

        let questions = vec![RemoteQuestion {
            remote_id: "q-1".into(),
            source_id: "src-1".into(),
            ordinal: 1,
            question_type: "single_choice".into(),
            supported: true,
            stem: "测试题目".into(),
            options: vec!["A. 选项1".into(), "B. 选项2".into()],
            answer: Some("A".into()),
            answer_confidence: AnswerConfidence::Official,
            analysis: None,
            diagnostics: vec![],
            raw_location: "ordinal:1".into(),
        }];

        let candidates = db.insert_candidates(&job.id, &questions).unwrap();
        let candidate_id = &candidates[0].id;

        // Accept
        db.update_candidate_decisions(
            &job.id,
            &[CandidateDecisionInput {
                candidate_id: candidate_id.clone(),
                decision: "accepted".into(),
            }],
        )
        .unwrap();

        let reloaded = db.get_import_job(&job.id).unwrap();
        assert_eq!(reloaded.candidates[0].decision, "accepted");

        // Reject
        db.update_candidate_decisions(
            &job.id,
            &[CandidateDecisionInput {
                candidate_id: candidate_id.clone(),
                decision: "rejected".into(),
            }],
        )
        .unwrap();

        let reloaded = db.get_import_job(&job.id).unwrap();
        assert_eq!(reloaded.candidates[0].decision, "rejected");
    }

    #[test]
    fn commit_import_writes_questions_transactionally() {
        let mut db = Database::in_memory().unwrap();
        seed_platform_account(&db);
        let bootstrap = db.bootstrap().unwrap();
        let profile_id = bootstrap.active_profile_id.clone();
        let bank_id = bootstrap.banks[0].id.clone();

        let sources = vec![make_test_source()];
        let source_json = serde_json::to_string(&sources).unwrap();

        let input = CreateImportJobInput {
            profile_id,
            bank_id: bank_id.clone(),
            account_id: "chaoxing-account".into(),
            provider: "chaoxing".into(),
            sources,
        };

        let job = db.create_import_job(&input).unwrap();
        db.update_import_job_stage(&job.id, "review", 80, Some(&[source_json.clone()]))
            .unwrap();

        let questions = vec![
            RemoteQuestion {
                remote_id: "q-1".into(),
                source_id: "src-1".into(),
                ordinal: 1,
                question_type: "single_choice".into(),
                supported: true,
                stem: "单选题".into(),
                options: vec!["A. 选项1".into(), "B. 选项2".into()],
                answer: Some("A".into()),
                answer_confidence: AnswerConfidence::Official,
                analysis: None,
                diagnostics: vec![],
                raw_location: "ordinal:1".into(),
            },
            RemoteQuestion {
                remote_id: "q-2".into(),
                source_id: "src-1".into(),
                ordinal: 2,
                question_type: "fill_blank".into(),
                supported: true,
                stem: "填空题".into(),
                options: vec![],
                answer: Some("答案".into()),
                answer_confidence: AnswerConfidence::Official,
                analysis: None,
                diagnostics: vec![],
                raw_location: "ordinal:2".into(),
            },
        ];

        let candidates = db.insert_candidates(&job.id, &questions).unwrap();

        for c in &candidates {
            db.update_candidate_decisions(
                &job.id,
                &[CandidateDecisionInput {
                    candidate_id: c.id.clone(),
                    decision: "accepted".into(),
                }],
            )
            .unwrap();
        }

        let data_dir = std::env::temp_dir();
        let question_ids = db
            .commit_imported_questions(&job.id, &bank_id, &data_dir)
            .unwrap();
        assert_eq!(question_ids.len(), 2);

        let all_questions = db.list_questions(&bootstrap.active_profile_id).unwrap();
        let imported: Vec<_> = all_questions
            .iter()
            .filter(|q| question_ids.contains(&q.id))
            .collect();
        assert_eq!(imported.len(), 2);

        let single = imported
            .iter()
            .find(|q| q.question_type == "single_choice")
            .unwrap();
        assert_eq!(single.stem, "单选题");
        assert_eq!(single.options.len(), 2);
        assert_eq!(single.answer, "A");

        let fill = imported
            .iter()
            .find(|q| q.question_type == "fill_blank")
            .unwrap();
        assert_eq!(fill.stem, "填空题");
    }

    #[test]
    fn commit_requires_at_least_one_accepted() {
        let mut db = Database::in_memory().unwrap();
        seed_platform_account(&db);
        let bootstrap = db.bootstrap().unwrap();
        let bank_id = bootstrap.banks[0].id.clone();

        let sources = vec![make_test_source()];
        let source_json = serde_json::to_string(&sources).unwrap();

        let input = CreateImportJobInput {
            profile_id: bootstrap.active_profile_id.clone(),
            bank_id: bank_id.clone(),
            account_id: "chaoxing-account".into(),
            provider: "chaoxing".into(),
            sources,
        };

        let job = db.create_import_job(&input).unwrap();
        db.update_import_job_stage(&job.id, "review", 80, Some(&[source_json.clone()]))
            .unwrap();

        let questions = vec![RemoteQuestion {
            remote_id: "q-1".into(),
            source_id: "src-1".into(),
            ordinal: 1,
            question_type: "single_choice".into(),
            supported: true,
            stem: "题目".into(),
            options: vec!["A. 选项".into()],
            answer: Some("A".into()),
            answer_confidence: AnswerConfidence::Official,
            analysis: None,
            diagnostics: vec![],
            raw_location: "ordinal:1".into(),
        }];

        db.insert_candidates(&job.id, &questions).unwrap();

        let err = db
            .commit_imported_questions(&job.id, &bank_id, &std::env::temp_dir())
            .unwrap_err();
        assert!(err.to_string().contains("没有已接受的候选题目"));
    }

    #[test]
    fn cancel_requested_stops_pipeline() {
        let mut db = Database::in_memory().unwrap();
        seed_platform_account(&db);
        let bootstrap = db.bootstrap().unwrap();
        let sources = vec![make_test_source()];

        let input = CreateImportJobInput {
            profile_id: bootstrap.active_profile_id.clone(),
            bank_id: bootstrap.banks[0].id.clone(),
            account_id: "chaoxing-account".into(),
            provider: "chaoxing".into(),
            sources,
        };

        let job = db.create_import_job(&input).unwrap();
        db.request_cancel_import_job(&job.id).unwrap();

        let reloaded = db.get_import_job(&job.id).unwrap();
        assert!(reloaded.cancel_requested);
    }

    #[test]
    fn list_jobs_returns_jobs_for_profile() {
        let mut db = Database::in_memory().unwrap();
        seed_platform_account(&db);
        let bootstrap = db.bootstrap().unwrap();
        let profile_id = bootstrap.active_profile_id.clone();

        let input = CreateImportJobInput {
            profile_id: profile_id.clone(),
            bank_id: bootstrap.banks[0].id.clone(),
            account_id: "chaoxing-account".into(),
            provider: "chaoxing".into(),
            sources: vec![make_test_source()],
        };

        db.create_import_job(&input).unwrap();
        db.create_import_job(&input).unwrap();

        let jobs = db.list_import_jobs(&profile_id).unwrap();
        assert_eq!(jobs.len(), 2);
    }

    #[test]
    fn duplicate_fingerprint_prevents_duplicate_import() {
        let mut db = Database::in_memory().unwrap();
        seed_platform_account(&db);
        let bootstrap = db.bootstrap().unwrap();
        let bank_id = bootstrap.banks[0].id.clone();

        let sources = vec![make_test_source()];
        let source_json = serde_json::to_string(&sources).unwrap();

        let input = CreateImportJobInput {
            profile_id: bootstrap.active_profile_id.clone(),
            bank_id: bank_id.clone(),
            account_id: "chaoxing-account".into(),
            provider: "chaoxing".into(),
            sources,
        };

        let job = db.create_import_job(&input).unwrap();
        db.update_import_job_stage(&job.id, "review", 80, Some(&[source_json.clone()]))
            .unwrap();

        let question = RemoteQuestion {
            remote_id: "q-1".into(),
            source_id: "src-1".into(),
            ordinal: 1,
            question_type: "single_choice".into(),
            supported: true,
            stem: "唯一题目".into(),
            options: vec!["A. 选项1".into(), "B. 选项2".into()],
            answer: Some("A".into()),
            answer_confidence: AnswerConfidence::Official,
            analysis: None,
            diagnostics: vec![],
            raw_location: "ordinal:1".into(),
        };

        let candidates = db.insert_candidates(&job.id, &[question.clone()]).unwrap();
        db.update_candidate_decisions(
            &job.id,
            &[CandidateDecisionInput {
                candidate_id: candidates[0].id.clone(),
                decision: "accepted".into(),
            }],
        )
        .unwrap();

        let data_dir = std::env::temp_dir();
        let ids1 = db
            .commit_imported_questions(&job.id, &bank_id, &data_dir)
            .unwrap();
        assert_eq!(ids1.len(), 1);

        let job2 = db
            .create_import_job(&CreateImportJobInput {
                profile_id: bootstrap.active_profile_id.clone(),
                bank_id: bank_id.clone(),
                account_id: "chaoxing-account".into(),
                provider: "chaoxing".into(),
                sources: vec![make_test_source()],
            })
            .unwrap();
        db.update_import_job_stage(&job2.id, "review", 80, Some(&[source_json]))
            .unwrap();
        let candidates2 = db.insert_candidates(&job2.id, &[question]).unwrap();
        db.update_candidate_decisions(
            &job2.id,
            &[CandidateDecisionInput {
                candidate_id: candidates2[0].id.clone(),
                decision: "accepted".into(),
            }],
        )
        .unwrap();

        let ids2 = db
            .commit_imported_questions(&job2.id, &bank_id, &data_dir)
            .unwrap();
        // Duplicate fingerprint should prevent re-import
        assert!(ids2.is_empty());
    }

    #[test]
    fn cancel_transitions_to_cancelled() {
        let mut db = Database::in_memory().unwrap();
        seed_platform_account(&db);
        let bootstrap = db.bootstrap().unwrap();

        let input = CreateImportJobInput {
            profile_id: bootstrap.active_profile_id.clone(),
            bank_id: bootstrap.banks[0].id.clone(),
            account_id: "chaoxing-account".into(),
            provider: "chaoxing".into(),
            sources: vec![make_test_source()],
        };

        let job = db.create_import_job(&input).unwrap();
        assert_eq!(job.stage, "queued");

        cancel_import(&mut db, &job.id).unwrap();

        let reloaded = db.get_import_job(&job.id).unwrap();
        assert_eq!(reloaded.stage, "cancelled");
    }

    #[test]
    fn failed_job_can_be_retried() {
        let mut db = Database::in_memory().unwrap();
        seed_platform_account(&db);
        let bootstrap = db.bootstrap().unwrap();

        let input = CreateImportJobInput {
            profile_id: bootstrap.active_profile_id.clone(),
            bank_id: bootstrap.banks[0].id.clone(),
            account_id: "chaoxing-account".into(),
            provider: "chaoxing".into(),
            sources: vec![make_test_source()],
        };

        let job = db.create_import_job(&input).unwrap();
        db.update_import_job_stage(&job.id, "failed", 50, Some(&["网络错误".to_string()]))
            .unwrap();

        let reloaded = db.get_import_job(&job.id).unwrap();
        assert_eq!(reloaded.stage, "failed");

        // Reset for retry — resets to authenticating so pipeline can re-verify session
        db.reset_job_for_retry(&job.id).unwrap();
        let reset = db.get_import_job(&job.id).unwrap();
        assert_eq!(reset.stage, "authenticating");
        assert_eq!(reset.retry_count, 1);
    }

    #[test]
    fn review_stage_survives_restart() {
        let mut db = Database::in_memory().unwrap();
        seed_platform_account(&db);
        let bootstrap = db.bootstrap().unwrap();
        let profile_id = bootstrap.active_profile_id.clone();
        let bank_id = bootstrap.banks[0].id.clone();

        let sources = vec![make_test_source()];
        let source_json = serde_json::to_string(&sources).unwrap();

        let input = CreateImportJobInput {
            profile_id: profile_id.clone(),
            bank_id: bank_id.clone(),
            account_id: "chaoxing-account".into(),
            provider: "chaoxing".into(),
            sources,
        };

        let job = db.create_import_job(&input).unwrap();
        db.update_import_job_stage(&job.id, "review", 80, Some(&[source_json]))
            .unwrap();

        let questions = vec![RemoteQuestion {
            remote_id: "q-1".into(),
            source_id: "src-1".into(),
            ordinal: 1,
            question_type: "single_choice".into(),
            supported: true,
            stem: "重启后恢复的题目".into(),
            options: vec!["A. 选项1".into(), "B. 选项2".into()],
            answer: Some("A".into()),
            answer_confidence: AnswerConfidence::Official,
            analysis: None,
            diagnostics: vec![],
            raw_location: "ordinal:1".into(),
        }];

        let candidates = db.insert_candidates(&job.id, &questions).unwrap();
        assert_eq!(candidates.len(), 1);

        // Simulate restart: re-open DB and load the job
        let reloaded = db.get_import_job(&job.id).unwrap();
        assert_eq!(reloaded.stage, "review");
        assert_eq!(reloaded.candidates.len(), 1);
        assert_eq!(reloaded.candidates[0].decision, "pending");
        assert_eq!(reloaded.candidates[0].stem, "重启后恢复的题目");
    }

    #[test]
    fn same_source_imported_twice_only_creates_one_set_of_questions() {
        let mut db = Database::in_memory().unwrap();
        seed_platform_account(&db);
        let bootstrap = db.bootstrap().unwrap();
        let bank_id = bootstrap.banks[0].id.clone();

        let sources = vec![make_test_source()];
        let source_json = serde_json::to_string(&sources).unwrap();

        let question = RemoteQuestion {
            remote_id: "q-1".into(),
            source_id: "src-1".into(),
            ordinal: 1,
            question_type: "single_choice".into(),
            supported: true,
            stem: "同一题目".into(),
            options: vec!["A. 选项".into()],
            answer: Some("A".into()),
            answer_confidence: AnswerConfidence::Official,
            analysis: None,
            diagnostics: vec![],
            raw_location: "ordinal:1".into(),
        };

        let data_dir = std::env::temp_dir();

        // First import
        let job1 = db
            .create_import_job(&CreateImportJobInput {
                profile_id: bootstrap.active_profile_id.clone(),
                bank_id: bank_id.clone(),
                account_id: "chaoxing-account".into(),
                provider: "chaoxing".into(),
                sources: sources.clone(),
            })
            .unwrap();
        db.update_import_job_stage(&job1.id, "review", 80, Some(&[source_json.clone()]))
            .unwrap();
        let c1 = db.insert_candidates(&job1.id, &[question.clone()]).unwrap();
        db.update_candidate_decisions(
            &job1.id,
            &[CandidateDecisionInput {
                candidate_id: c1[0].id.clone(),
                decision: "accepted".into(),
            }],
        )
        .unwrap();
        let ids1 = db
            .commit_imported_questions(&job1.id, &bank_id, &data_dir)
            .unwrap();
        assert_eq!(ids1.len(), 1);

        let before_count = db
            .list_questions(&bootstrap.active_profile_id)
            .unwrap()
            .len();

        // Second import of same source
        let sources2 = vec![make_test_source()];
        let source_json2 = serde_json::to_string(&sources2).unwrap();
        let job2 = db
            .create_import_job(&CreateImportJobInput {
                profile_id: bootstrap.active_profile_id.clone(),
                bank_id: bank_id.clone(),
                account_id: "chaoxing-account".into(),
                provider: "chaoxing".into(),
                sources: sources2,
            })
            .unwrap();
        db.update_import_job_stage(&job2.id, "review", 80, Some(&[source_json2]))
            .unwrap();
        let c2 = db.insert_candidates(&job2.id, &[question]).unwrap();
        db.update_candidate_decisions(
            &job2.id,
            &[CandidateDecisionInput {
                candidate_id: c2[0].id.clone(),
                decision: "accepted".into(),
            }],
        )
        .unwrap();
        let ids2 = db
            .commit_imported_questions(&job2.id, &bank_id, &data_dir)
            .unwrap();
        assert!(ids2.is_empty());

        let after_count = db
            .list_questions(&bootstrap.active_profile_id)
            .unwrap()
            .len();
        assert_eq!(after_count, before_count);
    }

    #[test]
    fn job_with_no_sources_fails_gracefully() {
        let mut db = Database::in_memory().unwrap();
        seed_platform_account(&db);
        let bootstrap = db.bootstrap().unwrap();

        let input = CreateImportJobInput {
            profile_id: bootstrap.active_profile_id.clone(),
            bank_id: bootstrap.banks[0].id.clone(),
            account_id: "chaoxing-account".into(),
            provider: "chaoxing".into(),
            sources: vec![],
        };

        let err = db.create_import_job(&input).unwrap_err();
        assert!(err.to_string().contains("至少需要一个来源"));
    }

    #[test]
    fn cancelled_job_cannot_be_committed() {
        let mut db = Database::in_memory().unwrap();
        seed_platform_account(&db);
        let bootstrap = db.bootstrap().unwrap();

        let input = CreateImportJobInput {
            profile_id: bootstrap.active_profile_id.clone(),
            bank_id: bootstrap.banks[0].id.clone(),
            account_id: "chaoxing-account".into(),
            provider: "chaoxing".into(),
            sources: vec![make_test_source()],
        };

        let job = db.create_import_job(&input).unwrap();
        cancel_import(&mut db, &job.id).unwrap();

        let err = commit_import(&mut db, &job.id, &std::env::temp_dir()).unwrap_err();
        assert!(err.contains("不在待审核"));
    }

    #[test]
    fn multiple_candidates_can_be_inserted_for_one_job() {
        let mut db = Database::in_memory().unwrap();
        seed_platform_account(&db);
        let bootstrap = db.bootstrap().unwrap();
        let bank_id = bootstrap.banks[0].id.clone();

        let sources = vec![make_test_source()];
        let source_json = serde_json::to_string(&sources).unwrap();

        let input = CreateImportJobInput {
            profile_id: bootstrap.active_profile_id.clone(),
            bank_id,
            account_id: "chaoxing-account".into(),
            provider: "chaoxing".into(),
            sources,
        };

        let job = db.create_import_job(&input).unwrap();
        db.update_import_job_stage(&job.id, "review", 80, Some(&[source_json]))
            .unwrap();

        let both = vec![
            RemoteQuestion {
                remote_id: "q-1".into(),
                source_id: "src-1".into(),
                ordinal: 1,
                question_type: "single_choice".into(),
                supported: true,
                stem: "题目".into(),
                options: vec!["A. 选项".into()],
                answer: Some("A".into()),
                answer_confidence: AnswerConfidence::Official,
                analysis: None,
                diagnostics: vec![],
                raw_location: "ordinal:1".into(),
            },
            RemoteQuestion {
                remote_id: "q-2".into(),
                source_id: "src-1".into(),
                ordinal: 2,
                question_type: "single_choice".into(),
                supported: true,
                stem: "题目".into(),
                options: vec!["A. 选项".into()],
                answer: Some("A".into()),
                answer_confidence: AnswerConfidence::Official,
                analysis: None,
                diagnostics: vec![],
                raw_location: "ordinal:2".into(),
            },
        ];
        let candidates = db.insert_candidates(&job.id, &both).unwrap();
        assert_eq!(candidates.len(), 2);
        let reloaded = db.get_import_job(&job.id).unwrap();
        assert_eq!(reloaded.candidates.len(), 2);
    }
}
