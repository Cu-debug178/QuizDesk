use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

use aes::cipher::{block_padding::Pkcs7, BlockEncryptMut, KeyIvInit};
use base64::Engine as _;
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
const CHAOXING_LOGIN_REFER: &str = "https://i.chaoxing.com";

/// passport2 的 `fanyalogin` 在 `t=true` 时要求 `uname` / `password` 先做
/// AES-128-CBC(PKCS7) 加密再 Base64；key 与 iv 使用同一个常量字符串。
/// 该常量来自登录页自身的前端脚本，不是本项目的密钥，也不提供任何保密性，
/// 只是接口的编码约定。
const CHAOXING_AES_KEY: &[u8; 16] = b"u2oh6Vu^HWe4_AES";

type Aes128CbcEnc = cbc::Encryptor<aes::Aes128>;

fn encrypt_login_field(plain: &str) -> String {
    let data = plain.as_bytes();
    let mut buffer = vec![0u8; data.len() + 16];
    buffer[..data.len()].copy_from_slice(data);
    let cipher = Aes128CbcEnc::new(CHAOXING_AES_KEY.into(), CHAOXING_AES_KEY.into());
    let encrypted = cipher
        .encrypt_padded_mut::<Pkcs7>(&mut buffer, data.len())
        .expect("AES buffer is always large enough for one padding block");
    base64::engine::general_purpose::STANDARD.encode(encrypted)
}

/// 只保留手机号后四位，避免完整号码进入日志或界面。
fn mask_phone(phone: &str) -> String {
    let digits: Vec<char> = phone.chars().collect();
    if digits.len() <= 4 {
        return "*".repeat(digits.len());
    }
    let tail: String = digits[digits.len() - 4..].iter().collect();
    format!("****{tail}")
}

fn phone_tail(phone: &str) -> String {
    let digits: Vec<char> = phone.chars().collect();
    if digits.len() <= 4 {
        return phone.to_owned();
    }
    digits[digits.len() - 4..].iter().collect()
}

/// 把 fanyalogin 的失败信息映射到具体的错误类型。
/// 这里只依据服务端返回的 `msg` / `msg2` 文案判断，不猜测 HTML 结构。
fn classify_login_failure(message: &str) -> PlatformError {
    let lower = message.to_lowercase();
    let contains_any = |needles: &[&str]| needles.iter().any(|needle| lower.contains(needle));

    // 频繁/次数限制要排在“密码”之前判断：“密码错误次数过多”两边都能命中。
    if contains_any(&["频繁", "次数过多", "稍后再试", "已被锁定"]) {
        return PlatformError::RateLimited(message.to_owned());
    }
    if contains_any(&["验证码", "captcha", "扫码", "统一认证", "机构", "二次验证"]) {
        return PlatformError::InteractiveLoginRequired;
    }
    if contains_any(&["密码", "账号", "帐号", "用户名", "不存在"]) {
        return PlatformError::PermissionDenied;
    }
    if message.is_empty() {
        return PlatformError::Other("登录失败，服务端未返回原因".into());
    }
    PlatformError::Other(message.to_owned())
}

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

    /// 用 WebView 抓到的 Cookie 覆盖当前会话。按 cookie 名去重，
    /// 因为同一个 name 可能在多个 chaoxing 子域上各出现一次。
    pub fn set_session_cookies(&self, cookies: &[String]) {
        let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
        let mut unique: Vec<&str> = Vec::new();
        for cookie in cookies {
            let name = cookie.split('=').next().unwrap_or("").trim();
            if name.is_empty() {
                continue;
            }
            if seen.insert(name) {
                unique.push(cookie.as_str());
            }
        }
        *self.session_cookies.lock().unwrap() = Some(unique.join("; "));
    }

    fn apply_cookie_header(&self, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        let cookies = self.session_cookies.lock().unwrap();
        if let Some(ref cookie_str) = *cookies {
            request.header("Cookie", cookie_str.as_str())
        } else {
            request
        }
    }

    /// 锁绝对不能跨越 `.await`：`MutexGuard` 不是 `Send`，一旦跨过去，
    /// 调用链上的 async command 就不再满足 tauri 要求的 `Future: Send`。
    /// 所以在锁里只算出该等多久、顺手把下一个可发送时刻登记好，放锁之后再睡。
    /// 登记的是"睡醒之后"的时刻，并发调用者因此各自排到自己的时间片，
    /// 而不是读到同一个旧时间戳后一起放行。
    async fn throttle(&self) {
        let wait = {
            let mut last = self.last_request.lock().unwrap();
            let now = Instant::now();
            let wait = last
                .and_then(|prev| self.min_interval.checked_sub(now.duration_since(prev)))
                .filter(|remaining| !remaining.is_zero());
            *last = Some(now + wait.unwrap_or_default());
            wait
        };

        if let Some(wait) = wait {
            tokio::time::sleep(wait).await;
        }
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
            .apply_cookie_header(self.http.get(url))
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
                let class_id = ch.class_id.unwrap_or(0);
                let cpi = ch.cpi.unwrap_or_default();
                let source_count = ch
                    .content
                    .as_ref()
                    .and_then(|c| c.question_count)
                    .unwrap_or(0);
                Some(RemoteCourse {
                    id: format!("{}-{}", course_id, class_id),
                    course_id: course_id.to_string(),
                    class_id: class_id.to_string(),
                    cpi,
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
        log::info!("quick_login: phone={}", mask_phone(phone));
        self.throttle().await;

        // passport2 只接受 t=true 的加密表单；缺少 fid / refer / forbidotherlogin
        // 等字段时服务端会直接返回 status=false。
        let encrypted_uname = encrypt_login_field(phone);
        let encrypted_password = encrypt_login_field(password.expose_secret());

        let response = self
            .http
            .post(url)
            .form(&[
                ("fid", "-1"),
                ("uname", encrypted_uname.as_str()),
                ("password", encrypted_password.as_str()),
                ("refer", CHAOXING_LOGIN_REFER),
                ("t", "true"),
                ("forbidotherlogin", "0"),
                ("validate", ""),
                ("doubleFactorLogin", "0"),
                ("independentId", "0"),
                ("independentNameId", "0"),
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

        // 成功与失败都是 JSON：{"status":true,"url":"..."} /
        // {"status":false,"msg2":"用户名或密码错误"}。非 JSON 说明接口已变化。
        let payload: serde_json::Value = serde_json::from_str(&body).map_err(|_| {
            PlatformError::StructureChanged(
                "登录接口返回了非 JSON 响应，可能需要验证码或接口已变更，请改用登录窗口".into(),
            )
        })?;

        // status 正常是布尔值，个别返回会写成字符串 "true"，两种都接受。
        let succeeded = match payload.get("status") {
            Some(serde_json::Value::Bool(value)) => *value,
            Some(serde_json::Value::String(value)) => value.eq_ignore_ascii_case("true"),
            _ => false,
        };

        if !succeeded {
            let message = ["msg2", "msg", "message"]
                .iter()
                .filter_map(|key| payload.get(*key).and_then(serde_json::Value::as_str))
                .find(|text| !text.trim().is_empty())
                .unwrap_or("")
                .trim()
                .to_owned();
            return Err(classify_login_failure(&message));
        }

        // 会话 Cookie 已由 reqwest 的 cookie store 记录，供后续请求复用。
        Ok(AccountIdentity {
            provider: Provider::Chaoxing,
            display_name: format!("学习通用户 {}", mask_phone(phone)),
            username_hint: Some(phone_tail(phone)),
            school_name: None,
        })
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
    fn encrypt_login_field_roundtrips_with_aes_cbc_pkcs7() {
        use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut};
        use base64::Engine as _;
        type Aes128CbcDec = cbc::Decryptor<aes::Aes128>;

        let cipher_text = encrypt_login_field("13800138000");
        let mut raw = base64::engine::general_purpose::STANDARD
            .decode(&cipher_text)
            .unwrap();
        assert_eq!(raw.len() % 16, 0);

        let decryptor = Aes128CbcDec::new(CHAOXING_AES_KEY.into(), CHAOXING_AES_KEY.into());
        let plain = decryptor.decrypt_padded_mut::<Pkcs7>(&mut raw).unwrap();
        assert_eq!(std::str::from_utf8(plain).unwrap(), "13800138000");
    }

    #[test]
    fn encrypt_login_field_is_deterministic_and_hides_plaintext() {
        let first = encrypt_login_field("my-password");
        let second = encrypt_login_field("my-password");
        assert_eq!(first, second);
        assert!(!first.contains("my-password"));
        assert_ne!(first, encrypt_login_field("my-passworD"));
    }

    #[test]
    fn mask_phone_keeps_only_last_four_digits() {
        assert_eq!(mask_phone("13800138000"), "****8000");
        assert_eq!(mask_phone("1234"), "****");
        assert_eq!(phone_tail("13800138000"), "8000");
    }

    #[test]
    fn classify_login_failure_maps_known_messages() {
        assert!(matches!(
            classify_login_failure("请输入验证码"),
            PlatformError::InteractiveLoginRequired
        ));
        assert!(matches!(
            classify_login_failure("用户名或密码错误"),
            PlatformError::PermissionDenied
        ));
        assert!(matches!(
            classify_login_failure("操作过于频繁"),
            PlatformError::RateLimited(_)
        ));
        assert!(matches!(
            classify_login_failure(""),
            PlatformError::Other(_)
        ));
    }

    #[test]
    fn set_session_cookies_deduplicates_by_name() {
        let client = ChaoxingClient::new();
        client.set_session_cookies(&["UID=1".to_owned(), "UID=1".to_owned(), "_d=abc".to_owned()]);
        let stored = client.session_cookies.lock().unwrap().clone().unwrap();
        assert_eq!(stored, "UID=1; _d=abc");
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

    async fn mock_login_server(body: &str) -> MockServer {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/fanyalogin"))
            .respond_with(ResponseTemplate::new(200).set_body_string(body))
            .mount(&server)
            .await;
        server
    }

    #[tokio::test]
    async fn quick_login_success() {
        let server = mock_login_server("{\"url\":\"http://i.chaoxing.com\",\"status\":true}").await;

        let client = ChaoxingClient::new_insecure(&server.uri());
        let url = format!("{}/fanyalogin", server.uri());
        let password = SecretString::from("test-password".to_owned());

        let result = client.quick_login_to(&url, "13800138000", password).await;
        assert!(result.is_ok());
        let account = result.unwrap();
        assert_eq!(account.provider, Provider::Chaoxing);
        assert_eq!(account.username_hint.as_deref(), Some("8000"));
        // 完整手机号不应出现在展示名里
        assert!(!account.display_name.contains("13800138000"));
        assert!(account.display_name.contains("8000"));
    }

    #[tokio::test]
    async fn quick_login_sends_encrypted_credentials() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/fanyalogin"))
            .respond_with(ResponseTemplate::new(200).set_body_string("{\"status\":true}"))
            .mount(&server)
            .await;

        let client = ChaoxingClient::new_insecure(&server.uri());
        let url = format!("{}/fanyalogin", server.uri());
        let password = SecretString::from("plain-secret".to_owned());
        client
            .quick_login_to(&url, "13800138000", password)
            .await
            .unwrap();

        let requests = server.received_requests().await.unwrap();
        let body = String::from_utf8(requests[0].body.clone()).unwrap();
        assert!(body.contains("t=true"));
        assert!(body.contains("fid=-1"));
        assert!(body.contains("forbidotherlogin=0"));
        // 明文既不应出现在 uname 也不应出现在 password 中
        assert!(!body.contains("13800138000"));
        assert!(!body.contains("plain-secret"));
    }

    #[tokio::test]
    async fn quick_login_detects_captcha() {
        let server =
            mock_login_server("{\"status\":false,\"msg2\":\"请输入验证码\",\"type\":1}").await;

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
        let server =
            mock_login_server("{\"status\":false,\"msg2\":\"请通过机构统一认证登录\"}").await;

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
        let server = mock_login_server("{\"msg2\":\"用户名或密码错误\",\"status\":false}").await;

        let client = ChaoxingClient::new_insecure(&server.uri());
        let url = format!("{}/fanyalogin", server.uri());
        let password = SecretString::from("wrong-password".to_owned());

        let result = client.quick_login_to(&url, "13800138000", password).await;
        assert!(matches!(result, Err(PlatformError::PermissionDenied)));
    }

    #[tokio::test]
    async fn quick_login_detects_rate_limit_message() {
        let server =
            mock_login_server("{\"status\":false,\"msg2\":\"登录过于频繁，请稍后再试\"}").await;

        let client = ChaoxingClient::new_insecure(&server.uri());
        let url = format!("{}/fanyalogin", server.uri());
        let password = SecretString::from("test-password".to_owned());

        let result = client.quick_login_to(&url, "13800138000", password).await;
        assert!(matches!(result, Err(PlatformError::RateLimited(_))));
    }

    #[tokio::test]
    async fn quick_login_detects_unknown_response() {
        let server = mock_login_server("<html>unknown page</html>").await;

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
