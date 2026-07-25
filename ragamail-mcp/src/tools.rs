use crate::RagamailMcp;
use rmcp::model::{Content, ServerCapabilities, ServerInfo};
use rmcp::{tool, ServerHandler};
use schemars::JsonSchema;
use serde::Deserialize;

// ──────────────────────────────────────────────────────────────────────────────
// Tool parameter types
// ──────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize, JsonSchema, serde::Serialize)]
pub struct SearchEmailsParams {
    /// Search query string. Searches across subject, sender and body text.
    /// Uses SQLite FTS5 – you can use AND / OR / NOT / prefix* operators.
    #[schemars(description = "Full-text search query (subject, sender, body). Supports FTS5 syntax: AND, OR, NOT, prefix*")]
    pub query: String,

    /// Maximum number of results to return (default 25, max 100).
    #[schemars(description = "Maximum results to return (default 25, max 100)")]
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize, JsonSchema, serde::Serialize)]
pub struct GetEmailParams {
    /// The unique message ID.
    #[schemars(description = "Unique email message ID")]
    pub id: String,
}

#[derive(Debug, Deserialize, JsonSchema, serde::Serialize)]
pub struct ExecuteSqlParams {
    /// Read-only SQL query to execute against the ragamail database.
    /// The database contains tables: emails, labels, attachments, sync_state, email_search (FTS5).
    #[schemars(description = "Read-only SQL query. Tables: emails (id, thread_id, subject, from_address, to_address, date, snippet, body_html, body_text, is_read, labels_json), labels (id, name, label_type, unread_messages, total_messages), attachments (id, message_id, filename, mime_type, size), sync_state (key, value), email_search (FTS5: id, subject, from_address, body_text)")]
    pub sql: String,
}

// ──────────────────────────────────────────────────────────────────────────────
// Helper implementation block for status & logging
// ──────────────────────────────────────────────────────────────────────────────

impl RagamailMcp {
    fn is_mcp_enabled(&self) -> bool {
        let conn = match self.db.lock() {
            Ok(c) => c,
            Err(_) => return true,
        };
        let mut stmt = match conn.prepare("SELECT value FROM sync_state WHERE key = 'mcp_server_enabled'") {
            Ok(s) => s,
            Err(_) => return true,
        };
        let mut rows = match stmt.query_map([], |row| row.get::<_, String>(0)) {
            Ok(r) => r,
            Err(_) => return true,
        };
        if let Some(Ok(val)) = rows.next() {
            val == "true"
        } else {
            true // default to true if not set
        }
    }

    fn log_mcp_call(&self, method: &str, params: &serde_json::Value, response_str: &str, is_error: bool) {
        let conn = match self.db.lock() {
            Ok(c) => c,
            Err(_) => return,
        };
        let timestamp = chrono::Utc::now().timestamp_millis();
        let request_str = serde_json::to_string(params).unwrap_or_default();
        let _ = conn.execute(
            "INSERT INTO mcp_logs (timestamp, method, request, response, is_error) VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![timestamp, method, request_str, response_str, if is_error { 1 } else { 0 }],
        );
    }
}

// ──────────────────────────────────────────────────────────────────────────────
// Tool implementations
// ──────────────────────────────────────────────────────────────────────────────

#[tool(tool_box)]
impl RagamailMcp {
    /// Full-text search across emails using FTS5.
    #[tool(description = "Search emails using full-text search across subject, sender and body. Supports SQLite FTS5 syntax (AND, OR, NOT, prefix*). Returns matching email headers with id, subject, from, to, date, snippet, read status and labels.")]
    async fn search_emails(
        &self,
        #[tool(aggr)] params: SearchEmailsParams,
    ) -> Result<Content, String> {
        let method = "search_emails";
        let params_val = serde_json::to_value(&params).unwrap_or(serde_json::Value::Null);

        if !self.is_mcp_enabled() {
            let err_msg = "MCP server is currently disabled in the Ragamail UI.";
            self.log_mcp_call(method, &params_val, err_msg, true);
            return Err(err_msg.to_string());
        }

        let res: Result<Vec<serde_json::Value>, String> = async {
            let limit = params.limit.unwrap_or(25).min(100);
            let conn = self.db.lock().map_err(|e| {
                format!("DB lock error: {}", e)
            })?;

            let mut stmt = conn
                .prepare(
                    "SELECT e.id, e.thread_id, e.subject, e.from_address, e.to_address,
                            e.date, e.snippet, e.is_read, e.labels_json
                     FROM emails e
                     JOIN email_search s ON e.id = s.id
                     WHERE email_search MATCH ?1
                     ORDER BY rank, e.date DESC
                     LIMIT ?2",
                )
                .map_err(|e| format!("SQL prepare: {}", e))?;

            let rows = stmt
                .query_map(rusqlite::params![params.query, limit], |row| {
                    row_to_json(row)
                })
                .map_err(|e| format!("SQL query: {}", e))?;

            let results: Vec<serde_json::Value> = rows.filter_map(|r| r.ok()).collect();
            Ok(results)
        }.await;

        match &res {
            Ok(val) => {
                let json = serde_json::to_string_pretty(val).unwrap_or_default();
                self.log_mcp_call(method, &params_val, &json, false);
                Ok(Content::text(json))
            }
            Err(e) => {
                self.log_mcp_call(method, &params_val, e, true);
                Err(e.clone())
            }
        }
    }

    /// Get full details for a single email by ID.
    #[tool(description = "Get full email details by message ID, including subject, sender, recipients, body text, HTML body, labels and attachments.")]
    async fn get_email(
        &self,
        #[tool(aggr)] params: GetEmailParams,
    ) -> Result<Content, String> {
        let method = "get_email";
        let params_val = serde_json::to_value(&params).unwrap_or(serde_json::Value::Null);

        if !self.is_mcp_enabled() {
            let err_msg = "MCP server is currently disabled in the Ragamail UI.";
            self.log_mcp_call(method, &params_val, err_msg, true);
            return Err(err_msg.to_string());
        }

        let res: Result<serde_json::Value, String> = async {
            let conn = self.db.lock().map_err(|e| {
                format!("DB lock error: {}", e)
            })?;

            let mut stmt = conn
                .prepare(
                    "SELECT id, thread_id, subject, from_address, to_address,
                            date, snippet, body_html, body_text, labels_json
                     FROM emails WHERE id = ?1",
                )
                .map_err(|e| format!("SQL prepare: {}", e))?;

            let mut email_rows = stmt
                .query_map(rusqlite::params![params.id], |row| {
                    let labels_json: String = row.get(9)?;
                    Ok(serde_json::json!({
                        "id": row.get::<_, String>(0)?,
                        "thread_id": row.get::<_, String>(1)?,
                        "subject": row.get::<_, String>(2)?,
                        "from_address": row.get::<_, String>(3)?,
                        "to_address": row.get::<_, String>(4)?,
                        "date": row.get::<_, i64>(5)?,
                        "snippet": row.get::<_, String>(6)?,
                        "body_html": row.get::<_, Option<String>>(7)?,
                        "body_text": row.get::<_, Option<String>>(8)?,
                        "labels": serde_json::from_str::<Vec<String>>(&labels_json).unwrap_or_default(),
                    }))
                })
                .map_err(|e| format!("SQL query: {}", e))?;

            let email = match email_rows.next() {
                Some(Ok(mut val)) => {
                    // Fetch attachments
                    if let Ok(mut att_stmt) = conn.prepare(
                        "SELECT id, filename, mime_type, size FROM attachments WHERE message_id = ?1",
                    ) {
                        if let Ok(att_rows) =
                            att_stmt.query_map(rusqlite::params![params.id], |row| {
                                Ok(serde_json::json!({
                                    "id": row.get::<_, String>(0)?,
                                    "filename": row.get::<_, String>(1)?,
                                    "mime_type": row.get::<_, String>(2)?,
                                    "size": row.get::<_, i64>(3)?,
                                }))
                            })
                        {
                            let attachments: Vec<serde_json::Value> =
                                att_rows.filter_map(|r| r.ok()).collect();
                            if let Some(obj) = val.as_object_mut() {
                                obj.insert("attachments".into(), serde_json::json!(attachments));
                            }
                        }
                    }
                    val
                }
                Some(Err(e)) => {
                    return Err(format!("Row read error: {}", e));
                }
                None => {
                    return Ok(serde_json::json!({
                        "error": format!("No email found with id '{}'", params.id)
                    }));
                }
            };
            Ok(email)
        }.await;

        match &res {
            Ok(val) => {
                let json = serde_json::to_string_pretty(val).unwrap_or_default();
                self.log_mcp_call(method, &params_val, &json, false);
                Ok(Content::text(json))
            }
            Err(e) => {
                self.log_mcp_call(method, &params_val, e, true);
                Err(e.clone())
            }
        }
    }

    /// Execute a read-only SQL query against the database.
    #[tool(description = "Execute a read-only SQL query against the ragamail database. Tables: emails, labels, attachments, sync_state, email_search (FTS5). Returns JSON array of result rows.")]
    async fn execute_sql(
        &self,
        #[tool(aggr)] params: ExecuteSqlParams,
    ) -> Result<Content, String> {
        let method = "execute_sql";
        let params_val = serde_json::to_value(&params).unwrap_or(serde_json::Value::Null);

        if !self.is_mcp_enabled() {
            let err_msg = "MCP server is currently disabled in the Ragamail UI.";
            self.log_mcp_call(method, &params_val, err_msg, true);
            return Err(err_msg.to_string());
        }

        let res: Result<serde_json::Value, String> = async {
            let sql = params.sql.trim();

            // Safety: reject write operations
            let upper = sql.to_uppercase();
            if upper.starts_with("INSERT")
                || upper.starts_with("UPDATE")
                || upper.starts_with("DELETE")
                || upper.starts_with("DROP")
                || upper.starts_with("ALTER")
                || upper.starts_with("CREATE")
            {
                return Err("Only read-only (SELECT) queries are allowed".to_string());
            }

            let conn = self.db.lock().map_err(|e| {
                format!("DB lock error: {}", e)
            })?;

            let mut stmt = conn
                .prepare(sql)
                .map_err(|e| format!("SQL prepare: {}", e))?;

            let column_names: Vec<String> = stmt.column_names().iter().map(|s| s.to_string()).collect();
            let column_count = stmt.column_count();

            let mut rows_cursor = stmt
                .query([])
                .map_err(|e| format!("SQL query: {}", e))?;

            let mut results = Vec::new();
            while let Some(row) = rows_cursor
                .next()
                .map_err(|e| format!("Row read: {}", e))?
            {
                let mut row_map = serde_json::Map::new();
                for i in 0..column_count {
                    let val = row
                        .get_ref(i)
                        .map_err(|e| format!("Column read: {}", e))?;
                    let json_val = match val {
                        rusqlite::types::ValueRef::Null => serde_json::Value::Null,
                        rusqlite::types::ValueRef::Integer(n) => serde_json::Value::Number(n.into()),
                        rusqlite::types::ValueRef::Real(f) => serde_json::Number::from_f64(f)
                            .map(serde_json::Value::Number)
                            .unwrap_or(serde_json::Value::Null),
                        rusqlite::types::ValueRef::Text(bytes) => {
                            let s = std::str::from_utf8(bytes).unwrap_or("");
                            serde_json::Value::String(s.to_string())
                        }
                        rusqlite::types::ValueRef::Blob(bytes) => {
                            serde_json::Value::String(format!("<Blob: {} bytes>", bytes.len()))
                        }
                    };
                    row_map.insert(column_names[i].clone(), json_val);
                }
                results.push(serde_json::Value::Object(row_map));
            }

            Ok(serde_json::json!({
                "columns": column_names,
                "row_count": results.len(),
                "rows": results,
            }))
        }.await;

        match &res {
            Ok(val) => {
                let json = serde_json::to_string_pretty(val).unwrap_or_default();
                self.log_mcp_call(method, &params_val, &json, false);
                Ok(Content::text(json))
            }
            Err(e) => {
                self.log_mcp_call(method, &params_val, e, true);
                Err(e.clone())
            }
        }
    }
}

// ──────────────────────────────────────────────────────────────────────────────
// ServerHandler – provides server metadata
// ──────────────────────────────────────────────────────────────────────────────

#[tool(tool_box)]
impl ServerHandler for RagamailMcp {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            instructions: Some(
                "Ragamail MCP server.  Provides tools to search and query emails \
                 stored in the local ragamail SQLite database.  Use search_emails for \
                 full-text search, get_email for full message details, and \
                 execute_sql for custom queries."
                    .into(),
            ),
            capabilities: ServerCapabilities::builder().enable_tools().build(),
            ..Default::default()
        }
    }
}

// ──────────────────────────────────────────────────────────────────────────────
// Helpers
// ──────────────────────────────────────────────────────────────────────────────

fn row_to_json(row: &rusqlite::Row) -> rusqlite::Result<serde_json::Value> {
    let labels_json: String = row.get(8)?;
    let is_read: i32 = row.get(7)?;
    Ok(serde_json::json!({
        "id": row.get::<_, String>(0)?,
        "thread_id": row.get::<_, String>(1)?,
        "subject": row.get::<_, String>(2)?,
        "from_address": row.get::<_, String>(3)?,
        "to_address": row.get::<_, String>(4)?,
        "date": row.get::<_, i64>(5)?,
        "snippet": row.get::<_, String>(6)?,
        "is_read": is_read != 0,
        "labels": serde_json::from_str::<Vec<String>>(&labels_json).unwrap_or_default(),
    }))
}
