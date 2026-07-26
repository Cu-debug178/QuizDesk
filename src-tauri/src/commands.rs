use std::sync::Mutex;

use tauri::{AppHandle, Manager, State};

use crate::{
    db::Database,
    imports::service,
    models::*,
    platforms::chaoxing::auth::AuthManager,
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

#[tauri::command]
pub fn open_chaoxing_login(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state.auth_manager.open_login(&app)
}

#[tauri::command]
pub fn complete_chaoxing_login(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<PlatformAccountStatusDto, String> {
    state.auth_manager.complete_login(&app)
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

#[tauri::command]
pub fn quick_chaoxing_login(
    input: QuickLoginInput,
    state: State<'_, AppState>,
) -> Result<PlatformAccountStatusDto, String> {
    state.auth_manager.quick_login(&input.phone, input.password)
}

#[tauri::command]
pub fn discover_chaoxing_account(
    state: State<'_, AppState>,
) -> Result<PlatformAccountStatusDto, String> {
    state.auth_manager.discover_account_info()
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
            name: c.name,
            class_name: c.class_name,
            school_name: c.school_name,
            source_count: c.source_count,
        })
        .collect())
}

#[tauri::command]
pub fn discover_chaoxing_self_tests(
    input: DiscoverSelfTestsInput,
    state: State<'_, AppState>,
) -> Result<Vec<RemoteSourceDto>, String> {
    let sources = state
        .auth_manager
        .discover_self_tests(&input.course_id, &input.class_id, &input.cpi)?;
    Ok(sources
        .into_iter()
        .map(|s| RemoteSourceDto {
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
        })
        .collect())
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
pub fn get_import_job(
    job_id: String,
    state: State<'_, AppState>,
) -> Result<ImportJobDto, String> {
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
