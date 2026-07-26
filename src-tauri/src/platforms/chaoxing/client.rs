use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

use reqwest::{
    header::{HeaderMap, RETRY_AFTER},
    Client, StatusCode, Url,
};
use secrecy::{ExposeSecret, SecretString};

use crate::platforms::{PlatformError, RemoteSource, RemoteSnapshot};

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);
const MIN_INTERVAL: Duration = Duration::from_millis(600);
const MAX_BACKOFF: Duration = Duration::from_secs(30);
const BASE_BACKOFF: Duration = Duration::from_millis(800);

fn sanitize_url_for_log(url: &str) -> String {
    let parsed = Url::parse(url);
    let mut parsed = match parsed {
        Ok(value) => value,
        Err(_) => return "<redacted-url>".into(),
    };
    let sensitive_params = [
        "password", "passwd", "pwd", "token", "access_token", "auth", "authorization",
        "cookie", "session", "jsessionid", "phone", "mobile", "tel", "mobileNum",
        "uname", "name", "uid", "schoolid", "fid",
    ];
    {
        let mut query = parsed.query_pairs_mut();
        let redacted: Vec<_> = query
            .map(|(key, _)| {
                let lower = key.to_lowercase();
                if sensitive_params.iter().any(|param| lower.contains(param)) {
                    (key, "[redacted]".into())
                } else {
                    (key, key.to_string())
                }
            })
            .collect();
        query.clear();
        for (key, value) in redacted {
            query.append_pair(&key, &value);
        }
    }
    parsed.to_string()
}

fn classify_status(url: &str, status: StatusCode, body: &str) -> PlatformError {
    match status {
        StatusCode::TOO_MANY_REQUESTS => {
            PlatformError::RateLimited("HTTP 429".into())
        }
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
        }
    }

    #[cfg(any(test, feature = "test-utils"))]
    pub fn new_insecure(base_url: &str) -> Self {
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
        }
    }

    pub fn set_session_cookies(
        &mut self,
        _cookies: &[String],
    ) {
        // Session cookies are stored in reqwest's cookie store via the
        // WebView login flow. This method signature is reserved for
        // explicit cookie injection in Task 4.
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
                .http
                .get(url)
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
                let retry = parse_retry_after(response.headers())
                    .unwrap_or(backoff);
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
            .http
            .post(url)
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
        assert!(result.contains("[redacted]"));
        assert!(result.contains("user=test"));
    }

    #[test]
    fn sanitizes_token_and_session_params() {
        let result = sanitize_url_for_log(
            "https://example.com/api?token=abc123&session=xyz&page=1",
        );
        assert!(!result.contains("abc123"));
        assert!(!result.contains("xyz"));
        assert!(result.contains("page=1"));
    }

    #[test]
    fn sanitizes_phone_params() {
        let result = sanitize_url_for_log(
            "https://example.com/login?phone=13800138000&password=mypass",
        );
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
        let err = classify_status(
            "https://example.com",
            StatusCode::TOO_MANY_REQUESTS,
            "",
        );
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