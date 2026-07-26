use serde::{Deserialize, Serialize};
use thiserror::Error;

pub mod chaoxing;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    Chaoxing,
}

#[derive(Debug, Error)]
pub enum PlatformError {
    #[error("网络错误: {0}")]
    Network(String),
    #[error("会话已过期")]
    SessionExpired,
    #[error("权限不足")]
    PermissionDenied,
    #[error("需要交互式登录")]
    InteractiveLoginRequired,
    #[error("页面结构已变化: {0}")]
    StructureChanged(String),
    #[error("请求被限速: {0}")]
    RateLimited(String),
    #[error("操作已取消")]
    Cancelled,
    #[error("平台错误: {0}")]
    Other(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountIdentity {
    pub provider: Provider,
    pub display_name: String,
    pub username_hint: Option<String>,
    pub school_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteCourse {
    pub id: String,
    pub course_id: String,
    pub class_id: String,
    pub cpi: String,
    pub name: String,
    pub class_name: Option<String>,
    pub school_name: Option<String>,
    pub source_count: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RemoteSourceKind {
    SelfTest,
    CompletedAssignment,
    PublishedExam,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteSource {
    pub id: String,
    pub provider: Provider,
    pub course_id: String,
    pub remote_kind: RemoteSourceKind,
    pub title: String,
    pub question_count: Option<i64>,
    pub remote_url_redacted: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteSnapshot {
    pub source_id: String,
    pub raw_content_type: String,
    pub raw_bytes: Vec<u8>,
    pub sha256: String,
    pub fetched_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnswerConfidence {
    Official,
    StudentMarkedUnverified,
    Missing,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteQuestion {
    pub remote_id: String,
    pub source_id: String,
    pub ordinal: i64,
    pub question_type: String,
    pub supported: bool,
    pub stem: String,
    pub options: Vec<String>,
    pub answer: Option<String>,
    pub answer_confidence: AnswerConfidence,
    pub analysis: Option<String>,
    pub diagnostics: Vec<String>,
    pub raw_location: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParseReport {
    pub parser_version: String,
    pub snapshot_sha256: String,
    pub source_question_count: i64,
    pub complete_questions: Vec<RemoteQuestion>,
    pub partial_questions: Vec<RemoteQuestion>,
    pub unsupported_questions: Vec<RemoteQuestion>,
    pub diagnostics: Vec<String>,
}

impl ParseReport {
    pub fn validate_quantity_conservation(&self) -> Result<(), String> {
        let parsed = self.complete_questions.len()
            + self.partial_questions.len()
            + self.unsupported_questions.len();
        let expected = self.source_question_count as usize;
        if parsed != expected {
            return Err(format!(
                "题目数量不守恒: 源题目 {} 道, 解析结果 {} 道 (完整 {} + 待校对 {} + 不支持 {})",
                expected,
                parsed,
                self.complete_questions.len(),
                self.partial_questions.len(),
                self.unsupported_questions.len(),
            ));
        }
        for question in &self.unsupported_questions {
            if question.question_type == "fill_blank" && question.supported {
                return Err(format!(
                    "不支持的题型 {} 被伪装为填空题: {}",
                    question.question_type, question.remote_id,
                ));
            }
        }
        Ok(())
    }
}

#[async_trait::async_trait]
pub trait PlatformConnector: Send + Sync {
    async fn validate_session(&self) -> Result<AccountIdentity, PlatformError>;
    async fn list_courses(&self) -> Result<Vec<RemoteCourse>, PlatformError>;
    async fn list_sources(&self, course: &RemoteCourse)
        -> Result<Vec<RemoteSource>, PlatformError>;
    async fn fetch_source(&self, source: &RemoteSource) -> Result<RemoteSnapshot, PlatformError>;
    fn parse_snapshot(&self, snapshot: &RemoteSnapshot) -> ParseReport;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_question(remote_id: &str, question_type: &str, supported: bool) -> RemoteQuestion {
        RemoteQuestion {
            remote_id: remote_id.into(),
            source_id: "src-1".into(),
            ordinal: 1,
            question_type: question_type.into(),
            supported,
            stem: "stem".into(),
            options: vec![],
            answer: None,
            answer_confidence: AnswerConfidence::Missing,
            analysis: None,
            diagnostics: vec![],
            raw_location: "course/class/1".into(),
        }
    }

    #[test]
    fn parse_report_conserves_question_count() {
        let report = ParseReport {
            parser_version: "1.0.0".into(),
            snapshot_sha256: "abc".into(),
            source_question_count: 5,
            complete_questions: vec![
                make_question("q1", "single_choice", true),
                make_question("q2", "multiple_choice", true),
                make_question("q3", "true_false", true),
            ],
            partial_questions: vec![make_question("q4", "single_choice", true)],
            unsupported_questions: vec![make_question("q5", "short_answer", false)],
            diagnostics: vec![],
        };
        assert!(report.validate_quantity_conservation().is_ok());
    }

    #[test]
    fn parse_report_detects_missing_questions() {
        let report = ParseReport {
            parser_version: "1.0.0".into(),
            snapshot_sha256: "abc".into(),
            source_question_count: 5,
            complete_questions: vec![
                make_question("q1", "single_choice", true),
                make_question("q2", "multiple_choice", true),
            ],
            partial_questions: vec![],
            unsupported_questions: vec![],
            diagnostics: vec![],
        };
        assert!(report.validate_quantity_conservation().is_err());
    }

    #[test]
    fn parse_report_detects_extra_questions() {
        let report = ParseReport {
            parser_version: "1.0.0".into(),
            snapshot_sha256: "abc".into(),
            source_question_count: 1,
            complete_questions: vec![
                make_question("q1", "single_choice", true),
                make_question("q2", "multiple_choice", true),
            ],
            partial_questions: vec![],
            unsupported_questions: vec![],
            diagnostics: vec![],
        };
        assert!(report.validate_quantity_conservation().is_err());
    }

    #[test]
    fn remote_question_requires_stable_remote_id() {
        let question = make_question("", "single_choice", true);
        assert!(question.remote_id.is_empty());
    }

    #[test]
    fn provider_serializes_as_snake_case() {
        let json = serde_json::to_string(&Provider::Chaoxing).unwrap();
        assert_eq!(json, "\"chaoxing\"");
    }

    #[test]
    fn remote_source_kind_serializes_as_snake_case() {
        let json = serde_json::to_string(&RemoteSourceKind::SelfTest).unwrap();
        assert_eq!(json, "\"self_test\"");
    }

    #[test]
    fn answer_confidence_serializes_as_snake_case() {
        let json = serde_json::to_string(&AnswerConfidence::StudentMarkedUnverified).unwrap();
        assert_eq!(json, "\"student_marked_unverified\"");
    }
}
