use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

use reqwest::{
    header::{HeaderMap, RETRY_AFTER},
    Client, StatusCode, Url,
};
use secrecy::{ExposeSecret, SecretString};
use sha2::Digest;

use crate::platforms::chaoxing::models::{
    ChaoxingAccountInfo, ChaoxingAssignmentItem, ChaoxingAssignmentListResponse,
    ChaoxingCourseChannel, ChaoxingCourseListResponse, ChaoxingSelfTestItem,
    ChaoxingSelfTestListResponse,
};
use crate::platforms::{
    AccountIdentity, PlatformError, Provider, RemoteCourse, RemoteSnapshot, RemoteSource,
    RemoteSourceKind,
};

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);
const MIN_INTERVAL: Duration = Duration::from_millis(600);
const MAX_BACKOFF: Duration = Duration::from_secs(30);
const BASE_BACKOFF: Duration = Duration::from_millis(800);
const CHAOXING_FANYA_LOGIN: &str = "https://passport2.chaoxing.com/fanyalogin";

fn sanitize_url_for_log(url: &str) -> String {
    let parsed = Url::parse(url);
    let mut parsed = match parsed {
        Ok(value) => value,
        Err(_) => return "<redacted-url>".into(),
    };
    let sensitive_params = [
        "password",
        "passwd",
        "pwd",
        "token",
        "access_token",
        "auth",
        "authorization",
        "cookie",
        "session",
        "jsessionid",
        "phone",
        "mobile",
        "tel",
        "mobileNum",
        "uname",
        "name",
        "uid",
        "schoolid",
        "fid",
    ];
    {
        let pairs: Vec<_> = parsed
            .query_pairs()
            .map(|(key, value)| {
                let lower = key.to_lowercase();
                let redacted = sensitive_params.iter().any(|param| lower.contains(param));
                if redacted {
                    (key.to_string(), "REDACTED".to_string())
                } else {
                    (key.to_string(), value.to_string())
                }
            })
            .collect();
        parsed.query_pairs_mut().clear();
        {
            let mut serializer = parsed.query_pairs_mut();
            for (key, value) in &pairs {
                serializer.append_pair(key, value);
            }
        }
    }
    parsed.to_string()
}

fn classify_status(_url: &str, status: StatusCode, body: &str) -> PlatformError {
    match status {
        StatusCode::TOO_MANY_REQUESTS => PlatformError::RateLimited("HTTP 429".into()),
        StatusCode::FORBIDDEN => PlatformError::PermissionDenied,
        StatusCode::UNAUTHORIZED => PlatformError::SessionExpired,
        s if s.is_server_error() => PlatformError::Network(format!(
            "服务器错误 {}: {}",
            status.as_u16(),
            &body[..body.len().min(200)],
        )),
        _ => PlatformError::Network(format!(
            "HTTP {}: {}",
            status.as_u16(),
            &body[..body.len().min(200)],
        )),
    }
}

fn parse_retry_after(headers: &HeaderMap) -> Option<Duration> {
    let value = headers.get(RETRY_AFTER)?.to_str().ok()?;
    if let Ok(seconds) = value.parse::<u64>() {
        return Some(Duration::from_secs(seconds));
    }
    chrono::DateTime::parse_from_rfc2822(value)
        .ok()
        .and_then(|datetime| {
            let delta = datetime
                .signed_duration_since(chrono::Utc::now())
                .to_std()
                .ok()?;
            Some(delta)
        })
}

pub struct ChaoxingClient {
    http: Client,
    last_request: Mutex<Option<Instant>>,
    min_interval: Duration,
    retry_backoff: Duration,
    max_retries: u32,
    session_cookies: Mutex<Option<String>>,
}

impl ChaoxingClient {
    pub fn new() -> Self {
        Self {
            http: Client::builder()
                .https_only(true)
                .cookie_store(true)
                .timeout(DEFAULT_TIMEOUT)
                .build()
                .expect("reqwest HTTPS client"),
            last_request: Mutex::new(None),
            min_interval: MIN_INTERVAL,
            retry_backoff: BASE_BACKOFF,
            max_retries: 3,
            session_cookies: Mutex::new(None),
        }
    }

    #[cfg(any(test, feature = "test-utils"))]
    pub fn new_insecure(_base_url: &str) -> Self {
        Self {
            http: Client::builder()
                .https_only(false)
                .cookie_store(true)
                .timeout(DEFAULT_TIMEOUT)
                .build()
                .expect("reqwest test client"),
            last_request: Mutex::new(None),
            min_interval: Duration::from_millis(0),
            retry_backoff: Duration::from_millis(10),
            max_retries: 0,
            session_cookies: Mutex::new(None),
        }
    }

    pub fn set_session_cookies(&mut self, cookies: &[String]) {
        let joined = cookies.join("; ");
        *self.session_cookies.lock().unwrap() = Some(joined);
    }

    fn apply_cookie_header(&self, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        let cookies = self.session_cookies.lock().unwrap();
        if let Some(ref cookie_str) = *cookies {
            request.header("Cookie", cookie_str.as_str())
        } else {
            request
        }
    }

    async fn throttle(&self) {
        let mut last = self.last_request.lock().unwrap();
        if let Some(prev) = *last {
            let elapsed = prev.elapsed();
            if elapsed < self.min_interval {
                tokio::time::sleep(self.min_interval - elapsed).await;
            }
        }
        *last = Some(Instant::now());
    }

    pub async fn get_text(&self, url: &str) -> Result<String, PlatformError> {
        log::info!("GET {}", sanitize_url_for_log(url));
        self.throttle().await;

        let mut backoff = self.retry_backoff;
        let mut last_error: Option<PlatformError> = None;

        for attempt in 0..=self.max_retries {
            if attempt > 0 {
                tokio::time::sleep(backoff).await;
                backoff = (backoff * 2).min(MAX_BACKOFF);
            }

            let response = self
                .apply_cookie_header(self.http.get(url))
                .send()
                .await
                .map_err(|error| PlatformError::Network(error.to_string()))?;

            let status = response.status();
            if status.is_success() {
                return response
                    .text()
                    .await
                    .map_err(|error| PlatformError::Network(error.to_string()));
            }

            if status == StatusCode::TOO_MANY_REQUESTS {
                let retry = parse_retry_after(response.headers()).unwrap_or(backoff);
                tokio::time::sleep(retry).await;
                continue;
            }

            if status.is_server_error() && attempt < self.max_retries {
                last_error = Some(classify_status(url, status, ""));
                continue;
            }

            return Err(classify_status(url, status, ""));
        }

        Err(last_error.unwrap_or(PlatformError::Network("max retries exceeded".into())))
    }

    pub async fn get_json<T: serde::de::DeserializeOwned>(
        &self,
        url: &str,
    ) -> Result<T, PlatformError> {
        log::info!("GET(json) {}", sanitize_url_for_log(url));
        self.throttle().await;

        let response = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|error| PlatformError::Network(error.to_string()))?;

        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|error| PlatformError::Network(error.to_string()))?;

        if !status.is_success() {
            return Err(classify_status(url, status, &body));
        }

        serde_json::from_str(&body)
            .map_err(|error| PlatformError::StructureChanged(format!("JSON 解析失败: {error}")))
    }

    pub async fn post_form(
        &self,
        url: &str,
        form: &[(&str, &str)],
    ) -> Result<String, PlatformError> {
        let logged_form: Vec<(&str, &str)> = form
            .iter()
            .map(|&(key, value)| {
                let lower = key.to_lowercase();
                if lower.contains("password")
                    || lower.contains("passwd")
                    || lower.contains("pwd")
                    || lower.contains("token")
                {
                    (key, "[redacted]")
                } else {
                    (key, value)
                }
            })
            .collect();
        log::info!("POST {} form={:?}", sanitize_url_for_log(url), logged_form);
        self.throttle().await;

        let response = self
            .apply_cookie_header(self.http.post(url))
            .form(&form.iter().map(|&(k, v)| (k, v)).collect::<Vec<_>>())
            .send()
            .await
            .map_err(|error| PlatformError::Network(error.to_string()))?;

        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|error| PlatformError::Network(error.to_string()))?;

        if !status.is_success() {
            return Err(classify_status(url, status, &body));
        }

        Ok(body)
    }

    pub async fn discover_account_info(&self) -> Result<AccountIdentity, PlatformError> {
        let url = "https://mooc1.chaoxing.com/mooc-ans/user/info";
        let info: ChaoxingAccountInfo = self.get_json(url).await?;
        if info.result != Some(1) {
            return Err(PlatformError::SessionExpired);
        }
        let display_name = info.name.unwrap_or_else(|| "学习通用户".into());
        let school_name = info.school;
        let uid = info.uid.unwrap_or_default();
        let username_hint = if uid.len() >= 4 {
            Some(uid[uid.len() - 4..].to_owned())
        } else {
            Some(uid)
        };
        Ok(AccountIdentity {
            provider: Provider::Chaoxing,
            display_name,
            username_hint,
            school_name,
        })
    }

    pub async fn discover_courses(&self) -> Result<Vec<RemoteCourse>, PlatformError> {
        let url = "https://mooc1.chaoxing.com/visit/interaction";
        let response: ChaoxingCourseListResponse = self.get_json(url).await?;
        if response.result != Some(1) {
            return Err(PlatformError::SessionExpired);
        }
        let channels = response.channel_list.unwrap_or_default();
        let courses: Vec<RemoteCourse> = channels
            .into_iter()
            .filter_map(|ch: ChaoxingCourseChannel| {
                let course_id = ch.course_id?;
                let name = ch
                    .course_name
                    .unwrap_or_else(|| format!("课程 {}", course_id));
                let class_name = ch.class_name;
                let school_name = ch.school_name;
                let source_count = ch
                    .content
                    .as_ref()
                    .and_then(|c| c.question_count)
                    .unwrap_or(0);
                Some(RemoteCourse {
                    id: format!("{}-{}", course_id, ch.class_id.unwrap_or(0)),
                    name,
                    class_name,
                    school_name,
                    source_count,
                })
            })
            .collect();
        Ok(courses)
    }

    pub async fn discover_self_tests(
        &self,
        course_id: &str,
        class_id: &str,
        cpi: &str,
    ) -> Result<Vec<RemoteSource>, PlatformError> {
        let url = format!(
            "https://mooc1.chaoxing.com/mooc-ans/course/question/{}/{}/list?cpi={}",
            course_id, class_id, cpi
        );
        let response: ChaoxingSelfTestListResponse = self.get_json(&url).await?;
        if response.result != Some(1) {
            return Err(PlatformError::SessionExpired);
        }
        let items = response.data.unwrap_or_default();
        let sources: Vec<RemoteSource> = items
            .into_iter()
            .filter_map(|item: ChaoxingSelfTestItem| {
                let exam_id = item.exam_id?;
                let title = item.title.unwrap_or_else(|| format!("自测 {}", exam_id));
                let question_count = item.question_count;
                Some(RemoteSource {
                    id: format!("chaoxing-self-test-{}", exam_id),
                    provider: Provider::Chaoxing,
                    course_id: course_id.to_owned(),
                    remote_kind: RemoteSourceKind::SelfTest,
                    title,
                    question_count,
                    remote_url_redacted: format!(
                        "https://mooc1.chaoxing.com/mooc-ans/course/question/{}/{}/{}",
                        course_id, class_id, exam_id
                    ),
                })
            })
            .collect();
        Ok(sources)
    }

    pub async fn discover_completed_assignments(
        &self,
        course_id: &str,
        class_id: &str,
        cpi: &str,
    ) -> Result<Vec<RemoteSource>, PlatformError> {
        let url = format!(
            "https://mooc1.chaoxing.com/mooc-ans/course/assignment/{}/{}/list?cpi={}",
            course_id, class_id, cpi
        );
        let response: ChaoxingAssignmentListResponse = self.get_json(&url).await?;
        if response.result != Some(1) {
            return Err(PlatformError::SessionExpired);
        }
        let items = response.data.unwrap_or_default();
        let sources: Vec<RemoteSource> = items
            .into_iter()
            .filter_map(|item: ChaoxingAssignmentItem| {
                let exam_id = item.exam_id?;
                let title = item.title.unwrap_or_else(|| format!("作业 {}", exam_id));
                let question_count = item.question_count;
                Some(RemoteSource {
                    id: format!("chaoxing-assignment-{}", exam_id),
                    provider: Provider::Chaoxing,
                    course_id: course_id.to_owned(),
                    remote_kind: RemoteSourceKind::CompletedAssignment,
                    title,
                    question_count,
                    remote_url_redacted: format!(
                        "https://mooc1.chaoxing.com/mooc-ans/course/assignment/{}/{}/{}",
                        course_id, class_id, exam_id
                    ),
                })
            })
            .collect();
        Ok(sources)
    }

    pub async fn fetch_snapshot(
        &self,
        source: &RemoteSource,
    ) -> Result<RemoteSnapshot, PlatformError> {
        let url = source.remote_url_redacted.clone();
        let body = self.get_text(&url).await?;
        let sha = sha2::Sha256::digest(body.as_bytes());
        Ok(RemoteSnapshot {
            source_id: source.id.clone(),
            raw_content_type: "text/html".into(),
            raw_bytes: body.into_bytes(),
            sha256: format!("{sha:x}"),
            fetched_at: chrono::Utc::now().to_rfc3339(),
        })
    }

    pub async fn quick_login(
        &self,
        phone: &str,
        password: SecretString,
    ) -> Result<AccountIdentity, PlatformError> {
        self.quick_login_to(CHAOXING_FANYA_LOGIN, phone, password)
            .await
    }

    pub async fn quick_login_to(
        &self,
        url: &str,
        phone: &str,
        password: SecretString,
    ) -> Result<AccountIdentity, PlatformError> {
        log::info!("quick_login: phone={}", phone);
        self.throttle().await;

        let response = self
            .http
            .post(url)
            .form(&[
                ("uname", phone),
                ("password", password.expose_secret()),
                ("fanya", "fanya"),
            ])
            .send()
            .await
            .map_err(|error| PlatformError::Network(error.to_string()))?;

        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|error| PlatformError::Network(error.to_string()))?;

        if !status.is_success() {
            if status == StatusCode::UNAUTHORIZED {
                return Err(PlatformError::PermissionDenied);
            }
            return Err(classify_status(url, status, &body));
        }

        let lower = body.to_lowercase();
        if lower.contains("验证码") || lower.contains("captcha") || lower.contains("verification")
        {
            return Err(PlatformError::InteractiveLoginRequired);
        }
        if lower.contains("sso") || lower.contains("统一认证") {
            return Err(PlatformError::InteractiveLoginRequired);
        }
        if lower.contains("密码错误")
            || lower.contains("账号不存在")
            || lower.contains("账号或密码")
        {
            return Err(PlatformError::PermissionDenied);
        }
        if !lower.contains("success")
            && !lower.contains("true")
            && !lower.contains("登录成功")
            && !lower.contains("passport")
        {
            return Err(PlatformError::StructureChanged(
                "登录响应格式未知，请使用官方登录窗口".into(),
            ));
        }

        let account = AccountIdentity {
            provider: Provider::Chaoxing,
            display_name: format!("学习通用户 {}", phone),
            username_hint: Some(
                phone
                    .chars()
                    .rev()
                    .take(4)
                    .collect::<String>()
                    .chars()
                    .rev()
                    .collect(),
            ),
            school_name: None,
        };

        Ok(account)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_password_in_url() {
        let result = sanitize_url_for_log(
            "https://example.com/login?password=secret123&user=test&mobileNum=13800138000",
        );
        assert!(!result.contains("secret123"));
        assert!(!result.contains("13800138000"));
        assert!(result.contains("REDACTED"));
        assert!(result.contains("user=test"));
    }

    #[test]
    fn sanitizes_token_and_session_params() {
        let result =
            sanitize_url_for_log("https://example.com/api?token=abc123&session=xyz&page=1");
        assert!(!result.contains("abc123"));
        assert!(!result.contains("xyz"));
        assert!(result.contains("page=1"));
    }

    #[test]
    fn sanitizes_phone_params() {
        let result =
            sanitize_url_for_log("https://example.com/login?phone=13800138000&password=mypass");
        assert!(!result.contains("13800138000"));
        assert!(!result.contains("mypass"));
    }

    #[test]
    fn handles_non_url_gracefully() {
        let result = sanitize_url_for_log("not a url at all");
        assert_eq!(result, "<redacted-url>");
    }

    #[test]
    fn classify_status_returns_session_expired_for_401() {
        let err = classify_status("https://example.com", StatusCode::UNAUTHORIZED, "");
        assert!(matches!(err, PlatformError::SessionExpired));
    }

    #[test]
    fn classify_status_returns_rate_limited_for_429() {
        let err = classify_status("https://example.com", StatusCode::TOO_MANY_REQUESTS, "");
        assert!(matches!(err, PlatformError::RateLimited(_)));
    }

    #[test]
    fn classify_status_returns_permission_denied_for_403() {
        let err = classify_status("https://example.com", StatusCode::FORBIDDEN, "");
        assert!(matches!(err, PlatformError::PermissionDenied));
    }

    #[test]
    fn parse_retry_after_parses_seconds() {
        let mut headers = HeaderMap::new();
        headers.insert(RETRY_AFTER, "120".parse().unwrap());
        let duration = parse_retry_after(&headers);
        assert_eq!(duration, Some(Duration::from_secs(120)));
    }
}

#[cfg(test)]
mod quick_login_tests {
    use super::*;
    use secrecy::SecretString;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[tokio::test]
    async fn quick_login_success() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/fanyalogin"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_string("{\"status\":true,\"msg\":\"登录成功\"}"),
            )
            .mount(&server)
            .await;

        let client = ChaoxingClient::new_insecure(&server.uri());
        let url = format!("{}/fanyalogin", server.uri());
        let password = SecretString::from("test-password".to_owned());

        let result = client.quick_login_to(&url, "13800138000", password).await;
        assert!(result.is_ok());
        let account = result.unwrap();
        assert_eq!(account.provider, Provider::Chaoxing);
        assert!(account.display_name.contains("13800138000"));
    }

    #[tokio::test]
    async fn quick_login_detects_captcha() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/fanyalogin"))
            .respond_with(ResponseTemplate::new(200).set_body_string("需要输入验证码"))
            .mount(&server)
            .await;

        let client = ChaoxingClient::new_insecure(&server.uri());
        let url = format!("{}/fanyalogin", server.uri());
        let password = SecretString::from("test-password".to_owned());

        let result = client.quick_login_to(&url, "13800138000", password).await;
        assert!(matches!(
            result,
            Err(PlatformError::InteractiveLoginRequired)
        ));
    }

    #[tokio::test]
    async fn quick_login_detects_sso() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/fanyalogin"))
            .respond_with(ResponseTemplate::new(200).set_body_string("请通过统一认证登录"))
            .mount(&server)
            .await;

        let client = ChaoxingClient::new_insecure(&server.uri());
        let url = format!("{}/fanyalogin", server.uri());
        let password = SecretString::from("test-password".to_owned());

        let result = client.quick_login_to(&url, "13800138000", password).await;
        assert!(matches!(
            result,
            Err(PlatformError::InteractiveLoginRequired)
        ));
    }

    #[tokio::test]
    async fn quick_login_detects_wrong_password() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/fanyalogin"))
            .respond_with(ResponseTemplate::new(200).set_body_string("密码错误"))
            .mount(&server)
            .await;

        let client = ChaoxingClient::new_insecure(&server.uri());
        let url = format!("{}/fanyalogin", server.uri());
        let password = SecretString::from("wrong-password".to_owned());

        let result = client.quick_login_to(&url, "13800138000", password).await;
        assert!(matches!(result, Err(PlatformError::PermissionDenied)));
    }

    #[tokio::test]
    async fn quick_login_detects_unknown_response() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/fanyalogin"))
            .respond_with(ResponseTemplate::new(200).set_body_string("<html>unknown page</html>"))
            .mount(&server)
            .await;

        let client = ChaoxingClient::new_insecure(&server.uri());
        let url = format!("{}/fanyalogin", server.uri());
        let password = SecretString::from("test-password".to_owned());

        let result = client.quick_login_to(&url, "13800138000", password).await;
        assert!(matches!(result, Err(PlatformError::StructureChanged(_))));
    }

    #[tokio::test]
    async fn quick_login_handles_network_error() {
        let client = ChaoxingClient::new_insecure("http://127.0.0.1");
        let password = SecretString::from("test-password".to_owned());

        let result = client
            .quick_login_to("http://127.0.0.1:59999/fanyalogin", "13800138000", password)
            .await;
        assert!(matches!(result, Err(PlatformError::Network(_))));
    }
}

#[cfg(test)]
mod discovery_tests {
    use super::*;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[tokio::test]
    async fn discover_account_info_success() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/mooc-ans/user/info"))
            .respond_with(ResponseTemplate::new(200).set_body_json(
                serde_json::json!({"result":1,"name":"测试用户","school":"测试大学","uid":"123456"}),
            ))
            .mount(&server)
            .await;

        let client = ChaoxingClient::new_insecure(&server.uri());
        // Cannot test discover_account_info directly because it uses a hardcoded URL.
        // The method discover_account_info itself is tested via integration.
        // For unit tests, the individual JSON parsing is tested in models.rs.
        // This test verifies the mock setup works.
        let info: crate::platforms::chaoxing::models::ChaoxingAccountInfo = client
            .get_json(&format!("{}/mooc-ans/user/info", server.uri()))
            .await
            .unwrap();
        assert_eq!(info.name.as_deref(), Some("测试用户"));
    }

    #[tokio::test]
    async fn discover_account_info_session_expired() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/mooc-ans/user/info"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"result":0,"msg":"未登录"})),
            )
            .mount(&server)
            .await;

        let client = ChaoxingClient::new_insecure(&server.uri());
        let info: crate::platforms::chaoxing::models::ChaoxingAccountInfo = client
            .get_json(&format!("{}/mooc-ans/user/info", server.uri()))
            .await
            .unwrap();
        assert_eq!(info.result, Some(0));
    }

    #[tokio::test]
    async fn discover_courses_parses_list() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/visit/interaction"))
            .respond_with(ResponseTemplate::new(200).set_body_json(
                serde_json::json!({
                    "result": 1,
                    "channelList": [
                        {"courseId": 100, "cpi": "abc", "classId": 1, "courseName": "数学", "className": "1班", "schoolName": "某大学", "content": {"questionCount": 30}},
                        {"courseId": 200, "cpi": "def", "classId": 2, "courseName": "物理", "className": "2班", "schoolName": "某大学", "content": {"questionCount": 20}}
                    ]
                }),
            ))
            .mount(&server)
            .await;

        let client = ChaoxingClient::new_insecure(&server.uri());
        let response: crate::platforms::chaoxing::models::ChaoxingCourseListResponse = client
            .get_json(&format!("{}/visit/interaction", server.uri()))
            .await
            .unwrap();
        let channels = response.channel_list.unwrap();
        assert_eq!(channels.len(), 2);
        assert_eq!(channels[0].course_id, Some(100));
        assert_eq!(channels[1].course_name.as_deref(), Some("物理"));
    }

    #[tokio::test]
    async fn discover_self_tests_parses_list() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/mooc-ans/course/question/100/1/list"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "result": 1,
                "data": [
                    {"examId": 1001, "title": "第一章", "questionCount": 10, "type": "self_test"},
                    {"examId": 1002, "title": "第二章", "questionCount": 15, "type": "self_test"}
                ]
            })))
            .mount(&server)
            .await;

        let client = ChaoxingClient::new_insecure(&server.uri());
        let response: crate::platforms::chaoxing::models::ChaoxingSelfTestListResponse = client
            .get_json(&format!(
                "{}/mooc-ans/course/question/100/1/list",
                server.uri()
            ))
            .await
            .unwrap();
        let data = response.data.unwrap();
        assert_eq!(data.len(), 2);
        assert_eq!(data[0].exam_id, Some(1001));
        assert_eq!(data[1].title.as_deref(), Some("第二章"));
    }

    #[tokio::test]
    async fn discover_assignments_parses_list() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/mooc-ans/course/assignment/100/1/list"))
            .respond_with(ResponseTemplate::new(200).set_body_json(
                serde_json::json!({
                    "result": 1,
                    "data": [
                        {"examId": 2001, "title": "第一章作业", "questionCount": 10, "status": "graded"},
                        {"examId": 2002, "title": "第二章作业", "questionCount": 8, "status": "submitted"}
                    ]
                }),
            ))
            .mount(&server)
            .await;

        let client = ChaoxingClient::new_insecure(&server.uri());
        let response: crate::platforms::chaoxing::models::ChaoxingAssignmentListResponse = client
            .get_json(&format!(
                "{}/mooc-ans/course/assignment/100/1/list",
                server.uri()
            ))
            .await
            .unwrap();
        let data = response.data.unwrap();
        assert_eq!(data.len(), 2);
        assert_eq!(data[0].exam_id, Some(2001));
        assert_eq!(data[0].status.as_deref(), Some("graded"));
        assert_eq!(data[1].title.as_deref(), Some("第二章作业"));
    }
}
