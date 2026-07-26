use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LegacySeed {
    pub schema_version: u32,
    pub bank: SeedBank,
    pub default_profile: SeedProfile,
    pub sources: Vec<SeedSource>,
    pub questions: Vec<SeedQuestion>,
    pub audit: SeedAudit,
}

#[derive(Debug, Deserialize)]
pub struct SeedBank {
    pub id: String,
    pub name: String,
    pub description: String,
}

#[derive(Debug, Deserialize)]
pub struct SeedProfile {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeedSource {
    pub id: String,
    pub original_name: String,
    pub source_type: String,
    pub sha256: String,
    pub size_bytes: u64,
    pub parse_status: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeedQuestion {
    pub id: String,
    pub source: String,
    pub source_type: String,
    pub number: i64,
    #[serde(rename = "type")]
    pub type_label: String,
    pub score: Option<f64>,
    pub stem: String,
    pub options: Vec<String>,
    pub answer: String,
    pub answer_source: String,
    pub student_answer: String,
    pub analysis: String,
    pub question_type: String,
    pub answer_status: String,
    pub source_file_id: String,
    pub duplicate_fingerprint: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeedAudit {
    pub total: usize,
    pub unique_ids: usize,
    pub source_files: usize,
    pub duplicate_groups: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileDto {
    pub id: String,
    pub name: String,
    pub is_active: bool,
}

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
            option_labels: (b'A'..=b'I')
                .map(|value| (value as char).to_string())
                .collect(),
            key_bindings: serde_json::json!({}),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BankDto {
    pub id: String,
    pub subject_id: String,
    pub name: String,
    pub description: String,
    pub question_count: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuestionOptionDto {
    pub key: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressDto {
    pub attempts: i64,
    pub correct: i64,
    pub wrong: i64,
    pub consecutive_correct: i64,
    pub status: String,
    pub last_reviewed_at: Option<String>,
}

impl Default for ProgressDto {
    fn default() -> Self {
        Self {
            attempts: 0,
            correct: 0,
            wrong: 0,
            consecutive_correct: 0,
            status: "new".into(),
            last_reviewed_at: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveSessionDto {
    pub id: String,
    pub bank_id: String,
    pub mode: String,
    pub current_position: i64,
    pub questions: Vec<SessionQuestionDto>,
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

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavePreferencesInput {
    pub profile_id: String,
    pub preferences: ProfilePreferencesDto,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionQuestionInput {
    pub question_id: String,
    pub option_order: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionQuestionDto {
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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionDto {
    pub id: String,
    pub question_count: usize,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetSessionPositionInput {
    pub session_id: String,
    pub profile_id: String,
    pub position: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FinishSessionInput {
    pub session_id: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionReportDto {
    pub session_id: String,
    pub question_count: i64,
    pub attempts: i64,
    pub correct: i64,
    pub wrong: i64,
    pub accuracy: i64,
    pub elapsed_ms: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitAttemptInput {
    pub session_id: String,
    pub profile_id: String,
    pub question_id: String,
    pub user_answer: String,
    pub elapsed_ms: i64,
    pub manual_correct: Option<bool>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttemptResultDto {
    pub attempt_id: String,
    pub is_correct: Option<bool>,
    pub grading_method: String,
    pub answer: String,
    pub answer_status: String,
    pub explanation: String,
    pub progress: ProgressDto,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverrideAttemptInput {
    pub attempt_id: String,
    pub is_correct: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformAccountStatusDto {
    pub id: String,
    pub provider: String,
    pub display_name: String,
    pub username_hint: Option<String>,
    pub status: String,
    pub last_authenticated_at: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickLoginInput {
    pub phone: String,
    pub password: secrecy::SecretString,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteCourseDto {
    pub id: String,
    pub course_id: String,
    pub class_id: String,
    pub cpi: String,
    pub name: String,
    pub class_name: Option<String>,
    pub school_name: Option<String>,
    pub source_count: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteSourceDto {
    pub id: String,
    pub provider: String,
    pub course_id: String,
    pub remote_kind: String,
    pub title: String,
    pub question_count: Option<i64>,
    pub remote_url_redacted: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoverSelfTestsInput {
    pub course_id: String,
    pub class_id: String,
    pub cpi: String,
}

// ── Import job DTOs ──

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSourceInput {
    pub id: String,
    pub course_id: String,
    pub class_id: String,
    pub cpi: String,
    pub remote_kind: String,
    pub title: String,
    pub question_count: Option<i64>,
    pub remote_url_redacted: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateImportJobInput {
    pub profile_id: String,
    pub bank_id: String,
    pub account_id: String,
    pub provider: String,
    pub sources: Vec<ImportSourceInput>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportJobDto {
    pub id: String,
    pub profile_id: String,
    pub bank_id: String,
    pub provider: Option<String>,
    pub account_id: Option<String>,
    pub stage: String,
    pub status: String,
    pub progress: i64,
    pub retry_count: i64,
    pub diagnostics: Option<Vec<String>>,
    pub cancel_requested: bool,
    pub candidates: Vec<ImportCandidateDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportCandidateDto {
    pub id: String,
    pub import_job_id: String,
    pub ordinal: i64,
    pub remote_id: String,
    pub question_type: String,
    pub supported: bool,
    pub stem: String,
    pub options: Vec<String>,
    pub answer: Option<String>,
    pub answer_confidence: String,
    pub analysis: Option<String>,
    pub diagnostics: Vec<String>,
    pub decision: String,
    pub duplicate_of_question_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCandidateDecisionsInput {
    pub job_id: String,
    pub decisions: Vec<CandidateDecisionInput>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CandidateDecisionInput {
    pub candidate_id: String,
    pub decision: String,
}
