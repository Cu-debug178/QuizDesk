use serde::Deserialize;

/// Chaoxing API response for a school/course listing.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChaoxingCourseListResponse {
    pub result: Option<i32>,
    pub msg: Option<String>,
    #[serde(rename = "channelList")]
    pub channel_list: Option<Vec<ChaoxingCourseChannel>>,
}

/// A course channel (one course in one class).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChaoxingCourseChannel {
    #[serde(rename = "courseId")]
    pub course_id: Option<i64>,
    pub cpi: Option<String>,
    #[serde(rename = "classId")]
    pub class_id: Option<i64>,
    #[serde(rename = "courseName")]
    pub course_name: Option<String>,
    #[serde(rename = "className")]
    pub class_name: Option<String>,
    #[serde(rename = "schoolName")]
    pub school_name: Option<String>,
    #[serde(rename = "content")]
    pub content: Option<ChaoxingCourseContent>,
}

/// Course content summary (question count, etc.).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChaoxingCourseContent {
    #[serde(rename = "questionCount")]
    pub question_count: Option<i64>,
    #[serde(rename = "examCount")]
    pub exam_count: Option<i64>,
    #[serde(rename = "taskCount")]
    pub task_count: Option<i64>,
}

/// Self-test question bank listing response.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChaoxingSelfTestListResponse {
    pub result: Option<i32>,
    pub msg: Option<String>,
    #[serde(rename = "data")]
    pub data: Option<Vec<ChaoxingSelfTestItem>>,
}

/// A single self-test item.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChaoxingSelfTestItem {
    #[serde(rename = "examId")]
    pub exam_id: Option<i64>,
    #[serde(rename = "title")]
    pub title: Option<String>,
    #[serde(rename = "questionCount")]
    pub question_count: Option<i64>,
    #[serde(rename = "type")]
    pub item_type: Option<String>,
}

/// Account information from Chaoxing.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChaoxingAccountInfo {
    pub result: Option<i32>,
    pub msg: Option<String>,
    #[serde(rename = "name")]
    pub name: Option<String>,
    #[serde(rename = "school")]
    pub school: Option<String>,
    #[serde(rename = "uid")]
    pub uid: Option<String>,
}

/// Completed assignment listing response.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChaoxingAssignmentListResponse {
    pub result: Option<i32>,
    pub msg: Option<String>,
    #[serde(rename = "data")]
    pub data: Option<Vec<ChaoxingAssignmentItem>>,
}

/// A single assignment item.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChaoxingAssignmentItem {
    #[serde(rename = "examId")]
    pub exam_id: Option<i64>,
    #[serde(rename = "title")]
    pub title: Option<String>,
    #[serde(rename = "questionCount")]
    pub question_count: Option<i64>,
    #[serde(rename = "status")]
    pub status: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_course_list_response() {
        let json = r#"{
            "result": 1,
            "msg": "success",
            "channelList": [
                {
                    "courseId": 12345,
                    "cpi": "abc123",
                    "classId": 67890,
                    "courseName": "高等数学",
                    "className": "2024级1班",
                    "schoolName": "测试大学",
                    "content": {
                        "questionCount": 50,
                        "examCount": 3,
                        "taskCount": 10
                    }
                }
            ]
        }"#;
        let parsed: ChaoxingCourseListResponse = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.result, Some(1));
        let channels = parsed.channel_list.unwrap();
        assert_eq!(channels.len(), 1);
        assert_eq!(channels[0].course_name.as_deref(), Some("高等数学"));
        assert_eq!(channels[0].course_id, Some(12345));
        assert_eq!(channels[0].cpi.as_deref(), Some("abc123"));
    }

    #[test]
    fn parse_empty_course_list() {
        let json = r#"{"result":1,"msg":"success","channelList":[]}"#;
        let parsed: ChaoxingCourseListResponse = serde_json::from_str(json).unwrap();
        assert!(parsed.channel_list.unwrap().is_empty());
    }

    #[test]
    fn parse_self_test_list() {
        let json = r#"{
            "result": 1,
            "data": [
                {"examId": 100, "title": "第一章自测", "questionCount": 20, "type": "self_test"},
                {"examId": 101, "title": "第二章自测", "questionCount": 15, "type": "self_test"}
            ]
        }"#;
        let parsed: ChaoxingSelfTestListResponse = serde_json::from_str(json).unwrap();
        let data = parsed.data.unwrap();
        assert_eq!(data.len(), 2);
        assert_eq!(data[0].exam_id, Some(100));
        assert_eq!(data[1].question_count, Some(15));
    }

    #[test]
    fn parse_account_info() {
        let json = r#"{
            "result": 1,
            "name": "张三",
            "school": "测试大学",
            "uid": "123456"
        }"#;
        let parsed: ChaoxingAccountInfo = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.name.as_deref(), Some("张三"));
        assert_eq!(parsed.school.as_deref(), Some("测试大学"));
    }

    #[test]
    fn course_id_is_stable_integer() {
        let json = r#"{
            "result": 1,
            "channelList": [{"courseId": 98765, "cpi": "xyz", "classId": 4321, "courseName": "物理", "className": "2班", "schoolName": "某大学", "content": {"questionCount": 30, "examCount": 2, "taskCount": 5}}]
        }"#;
        let parsed: ChaoxingCourseListResponse = serde_json::from_str(json).unwrap();
        let c = &parsed.channel_list.unwrap()[0];
        // Course ID must be stable — use numbers, not names
        assert!(c.course_id.is_some());
        assert!(c.course_id.unwrap() > 0);
    }

    #[test]
    fn parse_assignment_list() {
        let json = r#"{
            "result": 1,
            "data": [
                {"examId": 200, "title": "第一章作业", "questionCount": 10, "status": "graded"},
                {"examId": 201, "title": "第二章作业", "questionCount": 8, "status": "submitted"}
            ]
        }"#;
        let parsed: ChaoxingAssignmentListResponse = serde_json::from_str(json).unwrap();
        let data = parsed.data.unwrap();
        assert_eq!(data.len(), 2);
        assert_eq!(data[0].exam_id, Some(200));
        assert_eq!(data[0].status.as_deref(), Some("graded"));
        assert_eq!(data[1].status.as_deref(), Some("submitted"));
    }
}
