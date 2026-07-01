use crate::auth::AuthManager;
use crate::db::Db;
use crate::gmail::GmailClient;
use crate::types::{EmailDetail, EmailHeader, MailLabel};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, State};

pub struct DbState(pub Arc<Mutex<rusqlite::Connection>>);

#[tauri::command]
pub async fn authenticate(app_handle: AppHandle) -> Result<String, String> {
    AuthManager::start_oauth_flow(app_handle).await
}

#[tauri::command]
pub fn logout(db_state: State<'_, DbState>) -> Result<(), String> {
    // Delete keyring passwords
    AuthManager::delete_credentials()?;

    // Clear local database caches
    let conn = db_state.0.lock().map_err(|e| e.to_string())?;
    Db::delete_all_emails(&conn).map_err(|e| e.to_string())?;

    Ok(())
}

#[tauri::command]
pub fn get_auth_state() -> Result<Option<String>, String> {
    AuthManager::get_email_address()
}

#[tauri::command]
pub async fn sync_emails(db_state: State<'_, DbState>) -> Result<(), String> {
    // 1. Sync Labels
    let labels = GmailClient::fetch_labels().await?;
    {
        let conn = db_state.0.lock().map_err(|e| e.to_string())?;
        Db::update_labels(&conn, &labels).map_err(|e| e.to_string())?;
    }

    // 2. Fetch list of latest 100 messages from Gmail
    // In a production app, we would query the historyId delta.
    // For simplicity and completeness, we fetch the 100 most recent inbox items.
    let (messages, _) = GmailClient::fetch_messages_list(None, Some(100), None).await?;

    // 3. For each message, if it is not already in the DB, fetch it and insert it.
    // We lock the connection only during writing to keep reading responsive.
    for (msg_id, _) in messages {
        let exists = {
            let conn = db_state.0.lock().map_err(|e| e.to_string())?;
            Db::get_email_detail(&conn, &msg_id).map_err(|e| e.to_string())?.is_some()
        };

        if !exists {
            match GmailClient::fetch_message_details(&msg_id).await {
                Ok(detail) => {
                    let conn = db_state.0.lock().map_err(|e| e.to_string())?;
                    Db::insert_email(&conn, &detail).map_err(|e| e.to_string())?;
                }
                Err(e) => {
                    println!("Failed to fetch details for email {}: {}", msg_id, e);
                }
            }
        }
    }

    Ok(())
}

#[tauri::command]
pub fn get_emails(
    db_state: State<'_, DbState>,
    label: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<Vec<EmailHeader>, String> {
    let conn = db_state.0.lock().map_err(|e| e.to_string())?;
    let limit_val = limit.unwrap_or(50);
    let offset_val = offset.unwrap_or(0);
    Db::get_emails(&conn, label.as_deref(), limit_val, offset_val).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_email_detail(
    db_state: State<'_, DbState>,
    id: String,
) -> Result<Option<EmailDetail>, String> {
    let conn = db_state.0.lock().map_err(|e| e.to_string())?;
    Db::get_email_detail(&conn, &id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn search_emails(db_state: State<'_, DbState>, query: String) -> Result<Vec<EmailHeader>, String> {
    let conn = db_state.0.lock().map_err(|e| e.to_string())?;
    if query.trim().is_empty() {
        return Db::get_emails(&conn, None, 50, 0).map_err(|e| e.to_string());
    }
    Db::search_emails(&conn, &query).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_labels(db_state: State<'_, DbState>) -> Result<Vec<MailLabel>, String> {
    let conn = db_state.0.lock().map_err(|e| e.to_string())?;
    Db::get_labels(&conn).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn send_email(to: String, subject: String, body: String) -> Result<(), String> {
    GmailClient::send_email(&to, &subject, &body).await
}
