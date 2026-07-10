use crate::auth::AuthManager;
use crate::db::Db;
use crate::gmail::GmailClient;
use crate::types::{EmailDetail, EmailHeader, MailLabel};
use std::fs::OpenOptions;
use std::io::Write;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, State};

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
    let (messages, next_token) = GmailClient::fetch_messages_list(None, Some(100), None).await?;
    debug_log(&format!("[sync] fetch_messages_list returned {} messages, nextPageToken: {:?}", messages.len(), next_token));

    // 3. For each message, if it is not already in the DB, fetch it and insert it.
    // We lock the connection only during writing to keep reading responsive.
    let mut inserted = 0;
    let mut skipped = 0;
    for (msg_id, _) in &messages {
        let exists = {
            let conn = db_state.0.lock().map_err(|e| e.to_string())?;
            Db::get_email_detail(&conn, msg_id).map_err(|e| e.to_string())?.is_some()
        };

        if !exists {
            match GmailClient::fetch_message_details(msg_id).await {
                Ok(detail) => {
                    debug_log(&format!("[sync]   inserting msg {} with labels: {:?}", msg_id, detail.labels));
                    let conn = db_state.0.lock().map_err(|e| e.to_string())?;
                    Db::insert_email(&conn, &detail).map_err(|e| e.to_string())?;
                    inserted += 1;
                }
                Err(e) => {
                    debug_log(&format!("[sync]   FAILED to fetch details for email {}: {}", msg_id, e));
                }
            }
        } else {
            skipped += 1;
        }
    }
    debug_log(&format!("[sync] done: {} inserted, {} skipped", inserted, skipped));

    // Verify what's in the DB
    {
        let conn = db_state.0.lock().map_err(|e| e.to_string())?;
        let all_emails = Db::get_emails(&conn, None, 200, 0).map_err(|e| e.to_string())?;
        eprintln!("[sync] total emails in DB (no label filter): {}", all_emails.len());
        for e in &all_emails {
            eprintln!("[sync]   DB: id={}, subject={}, labels={:?}", e.id, e.subject, e.labels);
        }
        let inbox_emails = Db::get_emails(&conn, Some("INBOX"), 200, 0).map_err(|e| e.to_string())?;
        eprintln!("[sync] total emails in DB (INBOX filter): {}", inbox_emails.len());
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
    let results = Db::get_emails(&conn, label.as_deref(), limit_val, offset_val).map_err(|e| e.to_string())?;
    debug_log(&format!("[get_emails] label={:?} limit={} offset={} returned {} emails", label, limit_val, offset_val, results.len()));
    if results.is_empty() {
        // Dump all emails in DB to understand what's available
        let all = Db::get_emails(&conn, None, 200, 0).unwrap_or_default();
        debug_log(&format!("[get_emails] total emails in DB (no filter): {}", all.len()));
        for e in &all {
            debug_log(&format!("[get_emails]   available: id={} subject={} labels={:?}", e.id, e.subject, e.labels));
        }
    }
    Ok(results)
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

#[tauri::command]
pub fn execute_raw_sql(db_state: State<'_, DbState>, sql: String) -> Result<serde_json::Value, String> {
    let conn = db_state.0.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let column_names: Vec<String> = stmt.column_names().into_iter().map(|s| s.to_string()).collect();
    let column_count = stmt.column_count();

    if column_count == 0 {
        let affected_rows = stmt.execute([]).map_err(|e| e.to_string())?;
        return Ok(serde_json::json!({
            "type": "statement",
            "affected_rows": affected_rows
        }));
    }

    let mut rows = stmt.query([]).map_err(|e| e.to_string())?;
    let mut results = Vec::new();

    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        let mut row_map = serde_json::Map::new();
        for i in 0..column_count {
            let name = &column_names[i];
            let val = row.get_ref(i).map_err(|e| e.to_string())?;
            let json_val = match val {
                rusqlite::types::ValueRef::Null => serde_json::Value::Null,
                rusqlite::types::ValueRef::Integer(n) => serde_json::Value::Number(n.into()),
                rusqlite::types::ValueRef::Real(f) => {
                    if let Some(num) = serde_json::Number::from_f64(f) {
                        serde_json::Value::Number(num)
                    } else {
                        serde_json::Value::Null
                    }
                }
                rusqlite::types::ValueRef::Text(bytes) => {
                    let s = std::str::from_utf8(bytes).unwrap_or("");
                    serde_json::Value::String(s.to_string())
                }
                rusqlite::types::ValueRef::Blob(bytes) => {
                    serde_json::Value::String(format!("<Blob: {} bytes>", bytes.len()))
                }
            };
            row_map.insert(name.clone(), json_val);
        }
        results.push(serde_json::Value::Object(row_map));
    }

    Ok(serde_json::json!({
        "type": "query",
        "columns": column_names,
        "rows": results
    }))
}

