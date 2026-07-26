use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use secrecy::SecretString;
use tauri::{AppHandle, Manager, Url, WebviewUrl, WebviewWindowBuilder};

use crate::models::PlatformAccountStatusDto;
use crate::platforms::chaoxing::client::ChaoxingClient;
use crate::platforms::{
    AccountIdentity, PlatformError, RemoteCourse, RemoteSnapshot, RemoteSource,
};

const CHAOXING_LOGIN_URL: &str = "https://passport2.chaoxing.com/login";
const CHAOXING_LOGIN_WINDOW: &str = "chaoxing-login";
const CHAOXING_DOMAINS: &[&str] = &[
    "chaoxing.com",
    "passport2.chaoxing.com",
    "i.chaoxing.com",
    "mooc1.chaoxing.com",
    "mooc2-ans.chaoxing.com",
    "api.chaoxing.com",
];

#[derive(Default)]
struct AuthState {
    account: Option<AccountIdentity>,
    login_window_label: Option<String>,
}

pub struct AuthManager {
    /// 用 `Mutex<Arc<..>>` 而不是 `Mutex<ChaoxingClient>`：调用方先克隆出 `Arc`
    /// 再 `.await`，锁不会跨越 await 点（否则 async command 的 future 不是 Send）。
    /// 断开连接时整体替换 Arc，可以顺带丢弃 reqwest 内部的 cookie store。
    client: Mutex<Arc<ChaoxingClient>>,
    state: Mutex<AuthState>,
}

impl AuthManager {
    pub fn new() -> Self {
        Self {
            client: Mutex::new(Arc::new(ChaoxingClient::new())),
            state: Mutex::new(AuthState::default()),
        }
    }

    fn client(&self) -> Result<Arc<ChaoxingClient>, String> {
        Ok(self
            .client
            .lock()
            .map_err(|_| "auth state poisoned".to_owned())?
            .clone())
    }

    fn store_account(&self, account: Option<AccountIdentity>) -> Result<(), String> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "auth state poisoned".to_owned())?;
        state.account = account;
        Ok(())
    }

    fn connected_status(account: &AccountIdentity) -> PlatformAccountStatusDto {
        PlatformAccountStatusDto {
            id: "chaoxing-account".into(),
            provider: "chaoxing".into(),
            display_name: account.display_name.clone(),
            username_hint: account.username_hint.clone(),
            status: "connected".into(),
            last_authenticated_at: Some(chrono::Utc::now().to_rfc3339()),
        }
    }

    fn disconnected_status() -> PlatformAccountStatusDto {
        PlatformAccountStatusDto {
            id: "chaoxing-account".into(),
            provider: "chaoxing".into(),
            display_name: String::new(),
            username_hint: None,
            status: "disconnected".into(),
            last_authenticated_at: None,
        }
    }

    /// 必须从 **async** command 调用。
    /// `WebviewWindowBuilder::build()` 在 Windows 上于同步 command 中调用会死锁
    /// （wry#583），表现就是点“打开登录窗口”后既不弹窗也不报错。
    pub fn open_login(&self, app: &AppHandle) -> Result<(), String> {
        // 窗口已存在就直接聚焦，而不是报错——用户可能只是把它切到了后台。
        if let Some(existing) = app.get_webview_window(CHAOXING_LOGIN_WINDOW) {
            let _ = existing.show();
            let _ = existing.unminimize();
            let _ = existing.set_focus();
            return self.remember_login_window();
        }

        let url = Url::parse(CHAOXING_LOGIN_URL).map_err(|e| format!("invalid login URL: {e}"))?;

        // 注意：这里不持有任何锁，避免 build() 期间阻塞其它命令。
        WebviewWindowBuilder::new(app, CHAOXING_LOGIN_WINDOW, WebviewUrl::External(url))
            .title("学习通登录")
            .inner_size(480.0, 720.0)
            .min_inner_size(380.0, 560.0)
            .resizable(true)
            .center()
            .build()
            .map_err(|e| format!("无法创建登录窗口: {e}"))?;

        self.remember_login_window()
    }

    fn remember_login_window(&self) -> Result<(), String> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "auth state poisoned".to_owned())?;
        state.login_window_label = Some(CHAOXING_LOGIN_WINDOW.to_owned());
        Ok(())
    }

    /// 必须从 **async** command 调用（同样受 wry#583 影响：`close()` 等窗口方法
    /// 在同步 command 里也会死锁）。
    pub async fn complete_login(
        &self,
        app: &AppHandle,
    ) -> Result<PlatformAccountStatusDto, String> {
        let label = {
            let state = self
                .state
                .lock()
                .map_err(|_| "auth state poisoned".to_owned())?;
            state
                .login_window_label
                .clone()
                .unwrap_or_else(|| CHAOXING_LOGIN_WINDOW.to_owned())
        };

        let window = app
            .get_webview_window(&label)
            .ok_or("登录窗口已关闭，请先点击“打开登录窗口”")?;

        // 不再用 URL 关键词猜测是否登录成功：学习通登录后的落地页并不固定，
        // 唯一可靠的判据是拿到的 Cookie 能不能换到账号信息。
        let mut seen_names: HashSet<String> = HashSet::new();
        let mut cookies: Vec<String> = Vec::new();
        for domain in CHAOXING_DOMAINS {
            let parsed = Url::parse(&format!("https://{domain}"))
                .map_err(|e| format!("invalid domain URL: {e}"))?;
            if let Ok(domain_cookies) = window.cookies_for_url(parsed) {
                for cookie in domain_cookies {
                    if seen_names.insert(cookie.name().to_owned()) {
                        cookies.push(format!("{}={}", cookie.name(), cookie.value()));
                    }
                }
            }
        }

        if cookies.is_empty() {
            // 保留窗口，让用户接着登录，而不是把他刚填的东西关掉。
            return Err("还没有读到登录会话，请在登录窗口里完成登录后再点“我已登录，继续”".into());
        }

        let client = self.client()?;
        client.set_session_cookies(&cookies);

        // 只有“会话确实无效”才判定登录失败。网络错误 / 接口结构变化说明的是
        // 查询账号信息这一步坏了，而不是 Cookie 没拿到——那种情况下仍然连接，
        // 只把展示名退化成通用名称，避免因为一个附属接口挡住整个登录。
        let account = match client.discover_account_info().await {
            Ok(identity) => identity,
            Err(PlatformError::SessionExpired) => {
                return Err("登录尚未完成：读到的会话无效，请在登录窗口里完成登录后重试".into());
            }
            Err(error) => {
                log::warn!("已拿到会话但无法读取账号信息: {error}");
                AccountIdentity {
                    provider: crate::platforms::Provider::Chaoxing,
                    display_name: "学习通用户".into(),
                    username_hint: None,
                    school_name: None,
                }
            }
        };

        let status = Self::connected_status(&account);
        self.store_account(Some(account))?;

        let _ = window.close();
        if let Ok(mut state) = self.state.lock() {
            state.login_window_label = None;
        }

        Ok(status)
    }

    pub fn get_status(&self) -> Result<PlatformAccountStatusDto, String> {
        let state = self
            .state
            .lock()
            .map_err(|_| "auth state poisoned".to_owned())?;
        match &state.account {
            Some(account) => Ok(Self::connected_status(account)),
            None => Ok(Self::disconnected_status()),
        }
    }

    /// 必须从 **async** command 调用：内部是 `.await`，不能再用 `block_on`
    /// （在 tauri 的 async runtime 线程上调用 `block_on` 会 panic）。
    pub async fn quick_login(
        &self,
        phone: &str,
        password: SecretString,
    ) -> Result<PlatformAccountStatusDto, String> {
        let client = self.client()?;

        let account = match client.quick_login(phone, password).await {
            Ok(account) => account,
            Err(PlatformError::InteractiveLoginRequired) => {
                return Err(
                    "该账号需要验证码或学校统一认证，请改用下方的“打开登录窗口”登录".into(),
                );
            }
            Err(PlatformError::PermissionDenied) => {
                return Err("手机号或密码不正确".into());
            }
            Err(error) => return Err(error.to_string()),
        };

        // 登录接口只回一个 status=true；真实姓名和学校要再查一次，
        // 顺便验证 cookie 确实可用。失败不阻断登录，只是展示名退化。
        let account = match client.discover_account_info().await {
            Ok(enriched) => enriched,
            Err(_) => account,
        };

        let status = Self::connected_status(&account);
        self.store_account(Some(account))?;
        Ok(status)
    }

    pub fn discover_account_info(&self) -> Result<PlatformAccountStatusDto, String> {
        let client = self.client()?;
        match tauri::async_runtime::block_on(client.discover_account_info()) {
            Ok(account) => {
                let status = Self::connected_status(&account);
                self.store_account(Some(account))?;
                Ok(status)
            }
            Err(PlatformError::SessionExpired) => {
                self.store_account(None)?;
                Err("session_expired".into())
            }
            Err(err) => Err(err.to_string()),
        }
    }

    pub fn discover_courses(&self) -> Result<Vec<RemoteCourse>, String> {
        let client = self.client()?;
        match tauri::async_runtime::block_on(client.discover_courses()) {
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
        let client = self.client()?;
        match tauri::async_runtime::block_on(client.discover_self_tests(course_id, class_id, cpi)) {
            Ok(sources) => Ok(sources),
            Err(PlatformError::SessionExpired) => Err("session_expired".into()),
            Err(err) => Err(err.to_string()),
        }
    }

    pub fn discover_assignments(
        &self,
        course_id: &str,
        class_id: &str,
        cpi: &str,
    ) -> Result<Vec<RemoteSource>, String> {
        let client = self.client()?;
        match tauri::async_runtime::block_on(
            client.discover_completed_assignments(course_id, class_id, cpi),
        ) {
            Ok(sources) => Ok(sources),
            Err(PlatformError::SessionExpired) => Err("session_expired".into()),
            Err(err) => Err(err.to_string()),
        }
    }

    pub fn disconnect(&self) -> Result<PlatformAccountStatusDto, String> {
        self.store_account(None)?;
        // 换掉整个 client，连 reqwest 内部 cookie store 一起丢弃。
        let mut client = self
            .client
            .lock()
            .map_err(|_| "auth state poisoned".to_owned())?;
        *client = Arc::new(ChaoxingClient::new());
        Ok(Self::disconnected_status())
    }

    pub fn fetch_snapshot(&self, source: &RemoteSource) -> Result<RemoteSnapshot, String> {
        let client = self.client()?;
        tauri::async_runtime::block_on(client.fetch_snapshot(source)).map_err(|e| e.to_string())
    }
}

impl Default for AuthManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platforms::Provider;

    fn identity() -> AccountIdentity {
        AccountIdentity {
            provider: Provider::Chaoxing,
            display_name: "学习通用户 ****8000".into(),
            username_hint: Some("8000".into()),
            school_name: None,
        }
    }

    #[test]
    fn new_manager_reports_disconnected() {
        let manager = AuthManager::new();
        let status = manager.get_status().unwrap();
        assert_eq!(status.status, "disconnected");
        assert!(status.display_name.is_empty());
        assert!(status.last_authenticated_at.is_none());
    }

    #[test]
    fn stored_account_reports_connected() {
        let manager = AuthManager::new();
        manager.store_account(Some(identity())).unwrap();
        let status = manager.get_status().unwrap();
        assert_eq!(status.status, "connected");
        assert_eq!(status.username_hint.as_deref(), Some("8000"));
        assert!(status.last_authenticated_at.is_some());
    }

    #[test]
    fn disconnect_clears_account_and_swaps_client() {
        let manager = AuthManager::new();
        manager.store_account(Some(identity())).unwrap();
        // 持有旧 Arc，保证旧分配不会被释放后又被新 client 复用同一地址。
        let before = manager.client().unwrap();

        let status = manager.disconnect().unwrap();
        assert_eq!(status.status, "disconnected");
        assert_eq!(manager.get_status().unwrap().status, "disconnected");
        assert!(!Arc::ptr_eq(&before, &manager.client().unwrap()));
    }
}
