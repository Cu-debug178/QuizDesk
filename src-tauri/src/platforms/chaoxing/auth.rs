use std::sync::Mutex;

use secrecy::SecretString;
use tauri::{AppHandle, Manager, Url, WebviewUrl, WebviewWindowBuilder};

use crate::models::PlatformAccountStatusDto;
use crate::platforms::chaoxing::client::ChaoxingClient;
use crate::platforms::{
    AccountIdentity, PlatformError, Provider, RemoteCourse, RemoteSnapshot, RemoteSource,
};

const CHAOXING_LOGIN_URL: &str = "https://passport2.chaoxing.com/login";
const CHAOXING_DOMAINS: &[&str] = &[
    "chaoxing.com",
    "passport2.chaoxing.com",
    "i.chaoxing.com",
    "mooc1.chaoxing.com",
    "api.chaoxing.com",
];

pub struct ChaoxingAuthState {
    pub account: Option<AccountIdentity>,
    pub client: ChaoxingClient,
    pub login_window_label: Option<String>,
}

impl ChaoxingAuthState {
    pub fn new() -> Self {
        Self {
            account: None,
            client: ChaoxingClient::new(),
            login_window_label: None,
        }
    }
}

pub struct AuthManager {
    state: Mutex<ChaoxingAuthState>,
}

impl AuthManager {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(ChaoxingAuthState::new()),
        }
    }

    pub fn open_login(&self, app: &AppHandle) -> Result<(), String> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "auth state poisoned".to_owned())?;

        let label = "chaoxing-login";
        if app.get_webview_window(label).is_some() {
            return Err("登录窗口已打开".into());
        }

        let url = Url::parse(CHAOXING_LOGIN_URL).map_err(|e| format!("invalid login URL: {e}"))?;

        let _window = WebviewWindowBuilder::new(app, label, WebviewUrl::External(url))
            .title("学习通登录")
            .inner_size(420.0, 620.0)
            .resizable(false)
            .center()
            .build()
            .map_err(|e| format!("无法创建登录窗口: {e}"))?;

        state.login_window_label = Some(label.into());
        Ok(())
    }

    pub fn complete_login(&self, app: &AppHandle) -> Result<PlatformAccountStatusDto, String> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "auth state poisoned".to_owned())?;

        let label = state
            .login_window_label
            .take()
            .ok_or("没有打开的登录窗口")?;

        let window = app.get_webview_window(&label).ok_or("登录窗口已关闭")?;

        let current_url = window
            .url()
            .map_err(|e| format!("cannot read window URL: {e}"))?;
        let url_str = current_url.to_string();

        // Check if user landed on a known post-login page
        let login_success = CHAOXING_DOMAINS.iter().any(|domain| {
            url_str.contains(domain) && !url_str.contains("login") && !url_str.contains("passport")
        });

        if !login_success {
            window.close().ok();
            return Err("登录未完成，请重新尝试".into());
        }

        // Read cookies from the WebView for chaoxing domains
        let mut all_cookies: Vec<String> = Vec::new();
        for domain in CHAOXING_DOMAINS {
            let domain_url = format!("https://{domain}");
            let parsed = Url::parse(&domain_url).map_err(|e| format!("invalid domain URL: {e}"))?;
            if let Ok(cookies) = window.cookies_for_url(parsed) {
                for cookie in cookies {
                    all_cookies.push(format!("{}={}", cookie.name(), cookie.value()));
                }
            }
        }

        if all_cookies.is_empty() {
            window.close().ok();
            return Err("未能读取登录会话，请重试".into());
        }

        state.client.set_session_cookies(&all_cookies);

        // Build account identity from the session
        let account = AccountIdentity {
            provider: Provider::Chaoxing,
            display_name: "学习通用户".into(),
            username_hint: None,
            school_name: None,
        };

        let account_id = "chaoxing-account";
        let status = PlatformAccountStatusDto {
            id: account_id.into(),
            provider: "chaoxing".into(),
            display_name: account.display_name.clone(),
            username_hint: account.username_hint.clone(),
            status: "connected".into(),
            last_authenticated_at: Some(chrono::Utc::now().to_rfc3339()),
        };

        state.account = Some(account);

        window.close().ok();
        Ok(status)
    }

    pub fn get_status(&self) -> Result<PlatformAccountStatusDto, String> {
        let state = self
            .state
            .lock()
            .map_err(|_| "auth state poisoned".to_owned())?;
        match &state.account {
            Some(account) => Ok(PlatformAccountStatusDto {
                id: "chaoxing-account".into(),
                provider: "chaoxing".into(),
                display_name: account.display_name.clone(),
                username_hint: account.username_hint.clone(),
                status: "connected".into(),
                last_authenticated_at: Some(chrono::Utc::now().to_rfc3339()),
            }),
            None => Ok(PlatformAccountStatusDto {
                id: "chaoxing-account".into(),
                provider: "chaoxing".into(),
                display_name: String::new(),
                username_hint: None,
                status: "disconnected".into(),
                last_authenticated_at: None,
            }),
        }
    }

    pub fn quick_login(
        &self,
        phone: &str,
        password: SecretString,
    ) -> Result<PlatformAccountStatusDto, String> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "auth state poisoned".to_owned())?;

        let result = tauri::async_runtime::block_on(state.client.quick_login(phone, password));

        match result {
            Ok(account) => {
                state.account = Some(account.clone());
                let status = PlatformAccountStatusDto {
                    id: "chaoxing-account".into(),
                    provider: "chaoxing".into(),
                    display_name: account.display_name.clone(),
                    username_hint: account.username_hint.clone(),
                    status: "connected".into(),
                    last_authenticated_at: Some(chrono::Utc::now().to_rfc3339()),
                };
                Ok(status)
            }
            Err(PlatformError::InteractiveLoginRequired) => {
                Err("interactive_login_required".into())
            }
            Err(err) => Err(err.to_string()),
        }
    }

    pub fn discover_account_info(&self) -> Result<PlatformAccountStatusDto, String> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "auth state poisoned".to_owned())?;
        let result = tauri::async_runtime::block_on(state.client.discover_account_info());
        match result {
            Ok(account) => {
                state.account = Some(account.clone());
                Ok(PlatformAccountStatusDto {
                    id: "chaoxing-account".into(),
                    provider: "chaoxing".into(),
                    display_name: account.display_name.clone(),
                    username_hint: account.username_hint.clone(),
                    status: "connected".into(),
                    last_authenticated_at: Some(chrono::Utc::now().to_rfc3339()),
                })
            }
            Err(PlatformError::SessionExpired) => {
                state.account = None;
                Err("session_expired".into())
            }
            Err(err) => Err(err.to_string()),
        }
    }

    pub fn discover_courses(&self) -> Result<Vec<RemoteCourse>, String> {
        let state = self
            .state
            .lock()
            .map_err(|_| "auth state poisoned".to_owned())?;
        let result = tauri::async_runtime::block_on(state.client.discover_courses());
        match result {
            Ok(courses) => Ok(courses),
            Err(PlatformError::SessionExpired) => Err("session_expired".into()),
            Err(err) => Err(err.to_string()),
        }
    }

    pub fn discover_self_tests(
        &self,
        course_id: &str,
        class_id: &str,
        cpi: &str,
    ) -> Result<Vec<RemoteSource>, String> {
        let state = self
            .state
            .lock()
            .map_err(|_| "auth state poisoned".to_owned())?;
        let result = tauri::async_runtime::block_on(
            state.client.discover_self_tests(course_id, class_id, cpi),
        );
        match result {
            Ok(sources) => Ok(sources),
            Err(PlatformError::SessionExpired) => Err("session_expired".into()),
            Err(err) => Err(err.to_string()),
        }
    }

    pub fn disconnect(&self) -> Result<PlatformAccountStatusDto, String> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "auth state poisoned".to_owned())?;
        state.account = None;
        state.client = ChaoxingClient::new();
        Ok(PlatformAccountStatusDto {
            id: "chaoxing-account".into(),
            provider: "chaoxing".into(),
            display_name: String::new(),
            username_hint: None,
            status: "disconnected".into(),
            last_authenticated_at: None,
        })
    }

    pub fn fetch_snapshot(&self, source: &RemoteSource) -> Result<RemoteSnapshot, String> {
        let state = self
            .state
            .lock()
            .map_err(|_| "auth state poisoned".to_owned())?;
        let result = tauri::async_runtime::block_on(state.client.fetch_snapshot(source));
        result.map_err(|e| e.to_string())
    }
}
