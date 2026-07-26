use std::sync::Mutex;

use tauri::{AppHandle, State};

use crate::{
    db::Database,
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
