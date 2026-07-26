use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportStage {
    Queued,
    Authenticating,
    Discovering,
    Fetching,
    Parsing,
    Review,
    Importing,
    Completed,
    Failed,
    Cancelling,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CandidateDecision {
    Pending,
    Accepted,
    Rejected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountStatus {
    Connected,
    Expired,
    Disconnected,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_stage_only_accepts_known_values() {
        let stages = [
            ImportStage::Queued,
            ImportStage::Authenticating,
            ImportStage::Discovering,
            ImportStage::Fetching,
            ImportStage::Parsing,
            ImportStage::Review,
            ImportStage::Importing,
            ImportStage::Completed,
            ImportStage::Failed,
            ImportStage::Cancelling,
            ImportStage::Cancelled,
        ];
        let json = serde_json::to_string(&stages).unwrap();
        let parsed: Vec<ImportStage> = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.len(), 11);
        for (original, restored) in stages.iter().zip(parsed.iter()) {
            assert_eq!(original, restored);
        }
    }

    #[test]
    fn candidate_decision_only_accepts_known_values() {
        let decisions = [
            CandidateDecision::Pending,
            CandidateDecision::Accepted,
            CandidateDecision::Rejected,
        ];
        let json = serde_json::to_string(&decisions).unwrap();
        let parsed: Vec<CandidateDecision> = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.len(), 3);
    }

    #[test]
    fn account_status_only_accepts_known_values() {
        let statuses = [
            AccountStatus::Connected,
            AccountStatus::Expired,
            AccountStatus::Disconnected,
        ];
        let json = serde_json::to_string(&statuses).unwrap();
        let parsed: Vec<AccountStatus> = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.len(), 3);
    }

    #[test]
    fn import_stage_rejects_unknown_value() {
        let result: Result<ImportStage, _> = serde_json::from_str("\"unknown_phase\"");
        assert!(result.is_err());
    }

    #[test]
    fn candidate_decision_rejects_unknown_value() {
        let result: Result<CandidateDecision, _> = serde_json::from_str("\"deleted\"");
        assert!(result.is_err());
    }
}
