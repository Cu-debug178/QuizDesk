mod commands;
mod db;
mod imports;
mod models;
mod platforms;

use std::sync::Mutex;

use commands::AppState;
use db::Database;
use platforms::chaoxing::auth::AuthManager;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            let data_dir = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let resource_dir = app.path().resource_dir()?;
            let database = Database::open(
                &data_dir.join("quizdesk.sqlite3"),
                Some(&resource_dir),
                &data_dir,
            )?;
            app.manage(AppState {
                database: Mutex::new(database),
                auth_manager: AuthManager::new(),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::bootstrap,
            commands::create_profile,
            commands::activate_profile,
            commands::save_preferences,
            commands::start_session,
            commands::set_session_position,
            commands::finish_session,
            commands::submit_attempt,
            commands::override_attempt,
            commands::set_progress_status,
            commands::open_chaoxing_login,
            commands::complete_chaoxing_login,
            commands::get_platform_account_status,
            commands::disconnect_platform_account,
            commands::quick_chaoxing_login,
            commands::discover_chaoxing_account,
            commands::discover_chaoxing_courses,
            commands::discover_chaoxing_self_tests,
            commands::discover_chaoxing_assignments,
            commands::create_import_job,
            commands::run_import_pipeline,
            commands::get_import_job,
            commands::list_import_jobs,
            commands::update_candidate_decisions,
            commands::commit_import_job,
            commands::cancel_import_job,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
