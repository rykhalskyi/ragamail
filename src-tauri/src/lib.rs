mod auth;
mod db;
mod gmail;
mod types;
mod commands;

use commands::DbState;
use std::sync::{Arc, Mutex};
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            // Get app data directory to create the database file
            let app_dir = app.path().app_data_dir().expect("Failed to retrieve app data directory");
            std::fs::create_dir_all(&app_dir).expect("Failed to create app data directory");
            let db_path = app_dir.join("ragamail.db");
            
            // Initialize database
            let conn = db::Db::init(db_path).expect("Failed to initialize SQLite database");
            
            // Store database connection state in Tauri
            app.manage(DbState(Arc::new(Mutex::new(conn))));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::authenticate,
            commands::logout,
            commands::get_auth_state,
            commands::sync_emails,
            commands::get_emails,
            commands::get_email_detail,
            commands::search_emails,
            commands::get_labels,
            commands::send_email,
            commands::execute_raw_sql
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

