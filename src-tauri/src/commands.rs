use std::sync::Mutex;

use tauri::{AppHandle, Manager, State};

use crate::{
    db::Database, imports::service, models::*, platforms::chaoxing::auth::AuthManager,
    platforms::RemoteSource,
};

pub struct AppState {
    pub database: Mutex<Database>,
    pub auth_manager: AuthManager,
}

fn with_database<T>(
    state: State<'_, AppState>,
    action: impl FnOnce(&mut Database) -> crate::db::AppResult<T>,
) -> Result<T, String> {
    let mut database = state
        .database
        .lock()
        .map_err(|_| "数据库状态锁已损坏".to_owned())?;
    action(&mut database).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn bootstrap(state: State<'_, AppState>) -> Result<BootstrapDto, String> {
    with_database(state, |database| database.bootstrap())
}

#[tauri::command]
pub fn create_profile(name: String, state: State<'_, AppState>) -> Result<ProfileDto, String> {
    with_database(state, |database| database.create_profile(&name))
}

#[tauri::command]
pub fn activate_profile(
    profile_id: String,
    state: State<'_, AppState>,
) -> Result<BootstrapDto, String> {
    with_database(state, |database| {
        database.activate_profile(&profile_id)?;
        database.bootstrap()
    })
}

#[tauri::command]
pub fn save_preferences(
    input: SavePreferencesInput,
    state: State<'_, AppState>,
) -> Result<ProfilePreferencesDto, String> {
    with_database(state, |database| database.save_preferences(input))
}

#[tauri::command]
pub fn start_session(
    input: StartSessionInput,
    state: State<'_, AppState>,
) -> Result<SessionDto, String> {
    with_database(state, |database| database.start_session(input))
}

#[tauri::command]
pub fn set_session_position(
    input: SetSessionPositionInput,
    state: State<'_, AppState>,
) -> Result<(), String> {
    with_database(state, |database| {
        database.set_session_position(&input.session_id, &input.profile_id, input.position)
    })
}

#[tauri::command]
pub fn finish_session(
    input: FinishSessionInput,
    state: State<'_, AppState>,
) -> Result<SessionReportDto, String> {
    with_database(state, |database| database.finish_session(input))
}

#[tauri::command]
pub fn submit_attempt(
    input: SubmitAttemptInput,
    state: State<'_, AppState>,
) -> Result<AttemptResultDto, String> {
    with_database(state, |database| database.submit_attempt(input))
}

#[tauri::command]
pub fn override_attempt(
    input: OverrideAttemptInput,
    state: State<'_, AppState>,
) -> Result<AttemptResultDto, String> {
    with_database(state, |database| database.override_attempt(input))
}

#[tauri::command]
pub fn set_progress_status(
    profile_id: String,
    question_id: String,
    status: String,
    state: State<'_, AppState>,
) -> Result<ProgressDto, String> {
    with_database(state, |database| {
        database.set_progress_status(&profile_id, &question_id, &status)
    })
}

/// Persist a connected platform account to the database so import jobs can
/// reference it via foreign key. Login itself only holds the session in memory.
fn persist_account(
    state: &State<'_, AppState>,
    status: &PlatformAccountStatusDto,
) -> Result<(), String> {
    if status.status != "connected" {
        return Ok(());
    }
    let database = state
        .database
        .lock()
        .map_err(|_| "数据库状态锁已损坏".to_owned())?;
    database
        .ensure_platform_account(&status.id, &status.provider, &status.display_name)
        .map_err(|error| error.to_string())
}

/// 必须是 async command：在 Windows 上，同步 command 里创建 WebView 窗口会死锁
/// （wry#583，见 WebviewWindowBuilder 文档的 Known issues），表现就是
/// 点“打开登录窗口”之后什么都不弹、也不报错。
#[tauri::command]
pub async fn open_chaoxing_login(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    state.auth_manager.open_login(&app)
}

/// 同上：`WebviewWindow::close()` 等窗口方法在同步 command 里同样会死锁。
#[tauri::command]
pub async fn complete_chaoxing_login(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<PlatformAccountStatusDto, String> {
    let status = state.auth_manager.complete_login(&app).await?;
    persist_account(&state, &status)?;
    Ok(status)
}

#[tauri::command]
pub fn get_platform_account_status(
    state: State<'_, AppState>,
) -> Result<PlatformAccountStatusDto, String> {
    state.auth_manager.get_status()
}

#[tauri::command]
pub fn disconnect_platform_account(
    state: State<'_, AppState>,
) -> Result<PlatformAccountStatusDto, String> {
    state.auth_manager.disconnect()
}

/// async command：登录请求本身是 `.await`，不能在 tauri 的 async runtime 线程上
/// 再 `block_on`；同步 command 也会让登录期间整个界面卡住。
#[tauri::command]
pub async fn quick_chaoxing_login(
    input: QuickLoginInput,
    state: State<'_, AppState>,
) -> Result<PlatformAccountStatusDto, String> {
    let status = state
        .auth_manager
        .quick_login(&input.phone, input.password)
        .await?;
    persist_account(&state, &status)?;
    Ok(status)
}

#[tauri::command]
pub fn discover_chaoxing_account(
    state: State<'_, AppState>,
) -> Result<PlatformAccountStatusDto, String> {
    let status = state.auth_manager.discover_account_info()?;
    persist_account(&state, &status)?;
    Ok(status)
}

#[tauri::command]
pub fn discover_chaoxing_courses(
    state: State<'_, AppState>,
) -> Result<Vec<RemoteCourseDto>, String> {
    let courses = state.auth_manager.discover_courses()?;
    Ok(courses
        .into_iter()
        .map(|c| RemoteCourseDto {
            id: c.id,
            course_id: c.course_id,
            class_id: c.class_id,
            cpi: c.cpi,
            name: c.name,
            class_name: c.class_name,
            school_name: c.school_name,
            source_count: c.source_count,
        })
        .collect())
}

fn to_source_dto(s: RemoteSource) -> RemoteSourceDto {
    RemoteSourceDto {
        id: s.id,
        provider: "chaoxing".into(),
        course_id: s.course_id,
        remote_kind: serde_json::to_string(&s.remote_kind)
            .unwrap_or_else(|_| "\"self_test\"".into())
            .trim_matches('"')
            .to_owned(),
        title: s.title,
        question_count: s.question_count,
        remote_url_redacted: s.remote_url_redacted,
    }
}

#[tauri::command]
pub fn discover_chaoxing_self_tests(
    input: DiscoverSelfTestsInput,
    state: State<'_, AppState>,
) -> Result<Vec<RemoteSourceDto>, String> {
    let sources =
        state
            .auth_manager
            .discover_self_tests(&input.course_id, &input.class_id, &input.cpi)?;
    Ok(sources.into_iter().map(to_source_dto).collect())
}

#[tauri::command]
pub fn discover_chaoxing_assignments(
    input: DiscoverSelfTestsInput,
    state: State<'_, AppState>,
) -> Result<Vec<RemoteSourceDto>, String> {
    let sources =
        state
            .auth_manager
            .discover_assignments(&input.course_id, &input.class_id, &input.cpi)?;
    Ok(sources.into_iter().map(to_source_dto).collect())
}

// ── Import job commands ──

#[tauri::command]
pub fn create_import_job(
    input: CreateImportJobInput,
    state: State<'_, AppState>,
) -> Result<ImportJobDto, String> {
    with_database(state, |database| database.create_import_job(&input))
}

#[tauri::command]
pub fn run_import_pipeline(
    app: AppHandle,
    job_id: String,
    state: State<'_, AppState>,
) -> Result<ImportJobDto, String> {
    let data_dir = app
        .path()
        .app_local_data_dir()
        .map_err(|e| format!("无法获取数据目录: {e}"))?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| "数据库状态锁已损坏".to_owned())?;
    service::run_pipeline(&mut database, &state.auth_manager, &job_id, &data_dir)
}

#[tauri::command]
pub fn get_import_job(job_id: String, state: State<'_, AppState>) -> Result<ImportJobDto, String> {
    with_database(state, |database| database.get_import_job(&job_id))
}

#[tauri::command]
pub fn list_import_jobs(
    profile_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<ImportJobDto>, String> {
    with_database(state, |database| database.list_import_jobs(&profile_id))
}

#[tauri::command]
pub fn update_candidate_decisions(
    input: UpdateCandidateDecisionsInput,
    state: State<'_, AppState>,
) -> Result<ImportJobDto, String> {
    with_database(state, |database| {
        database.update_candidate_decisions(&input.job_id, &input.decisions)?;
        database.get_import_job(&input.job_id)
    })
}

#[tauri::command]
pub fn commit_import_job(
    app: AppHandle,
    job_id: String,
    state: State<'_, AppState>,
) -> Result<ImportJobDto, String> {
    let data_dir = app
        .path()
        .app_local_data_dir()
        .map_err(|e| format!("无法获取数据目录: {e}"))?;
    let mut database = state
        .database
        .lock()
        .map_err(|_| "数据库状态锁已损坏".to_owned())?;
    service::commit_import(&mut database, &job_id, &data_dir)
}

#[tauri::command]
pub fn cancel_import_job(
    job_id: String,
    state: State<'_, AppState>,
) -> Result<ImportJobDto, String> {
    let mut database = state
        .database
        .lock()
        .map_err(|_| "数据库状态锁已损坏".to_owned())?;
    service::cancel_import(&mut database, &job_id)
}
