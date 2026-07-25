mod auth;
mod db;
mod gmail;
mod types;
mod commands;

use commands::DbState;
use std::fs::OpenOptions;
use std::io::Write;
use std::sync::{Arc, Mutex};
use tauri::Manager;

fn debug_log(msg: &str) {
    if let Ok(mut f) = OpenOptions::new()
        .create(true)
        .append(true)
        .open("ragamail_debug.log")
    {
        let _ = writeln!(f, "{}", msg);
    }
    println!("{}", msg);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let build_ts = env!("BUILD_TIMESTAMP");
    debug_log(&format!("[ragamail] BUILD {} starting (v2 - catch_unwind + pagination + sql_fix)", build_ts));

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
            commands::execute_raw_sql,
            commands::get_mcp_status,
            commands::set_mcp_status,
            commands::get_mcp_logs,
            commands::clear_mcp_logs
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

