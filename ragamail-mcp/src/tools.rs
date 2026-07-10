use crate::RagamailMcp;
use rmcp::model::{Content, ServerCapabilities, ServerInfo, Tool};
use rmcp::{tool, tool_handler, tool_router, ServerHandler};
use schemars::JsonSchema;
use serde::Deserialize;

// ──────────────────────────────────────────────────────────────────────────────
// Tool parameter types
// ──────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SearchEmailsParams {
    /// Search query string.  Searches across subject, sender and body text.
    /// Uses SQLite FTS5 – you can use AND / OR / NOT / prefix* operators.
    #[schemars(description = "Full-text search query (subject, sender, body). Supports FTS5 syntax: AND, OR, NOT, prefix*")]
    pub query: String,

    /// Maximum number of results to return (default 25, max 100).
    #[schemars(description = "Maximum results to return (default 25, max 100)")]
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SearchByFieldParams {
    /// Filter by subject (substring, case-insensitive).
    #[schemars(description = "Filter by subject (case-insensitive substring match)")]
    pub subject: Option<String>,

    /// Filter by sender address (case-insensitive substring match).
    #[schemars(description = "Filter by sender / from address (case-insensitive substring)")]
    pub sender: Option<String>,

    /// Filter by recipient address (case-insensitive substring match).
    #[schemars(description = "Filter by recipient / to address (case-insensitive substring)")]
    pub recipient: Option<String>,

    /// Filter by body text (case-insensitive substring match).
    #[schemars(description = "Filter by body text content (case-insensitive substring)")]
    pub body: Option<String>,

    /// Maximum number of results to return (default 25, max 100).
    #[schemars(description = "Maximum results to return (default 25, max 100)")]
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetEmailParams {
    /// The unique message ID.
    #[schemars(description = "Unique email message ID")]
    pub id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListEmailsParams {
    /// Optional Gmail label to filter by (e.g. INBOX, SENT, STARRED, UNREAD).
    #[schemars(description = "Gmail label to filter by (e.g. INBOX, SENT, STARRED, UNREAD)")]
    pub label: Option<String>,

    /// Maximum number of results (default 25, max 200).
    #[schemars(description = "Maximum results to return (default 25, max 200)")]
    pub limit: Option<i64>,

    /// Offset for pagination (default 0).
    #[schemars(description = "Pagination offset (default 0)")]
    pub offset: Option<i64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ExecuteSqlParams {
    /// Read-only SQL query to execute against the ragamail database.
    /// The database contains tables: emails, labels, attachments, sync_state, email_search (FTS5).
    #[schemars(description = "Read-only SQL query. Tables: emails (id, thread_id, subject, from_address, to_address, date, snippet, body_html, body_text, is_read, labels_json), labels (id, name, label_type, unread_messages, total_messages), attachments (id, message_id, filename, mime_type, size), sync_state (key, value), email_search (FTS5: id, subject, from_address, body_text)")]
    pub sql: String,
}

// ──────────────────────────────────────────────────────────────────────────────
// Tool implementations
// ──────────────────────────────────────────────────────────────────────────────

#[tool_router]
impl RagamailMcp {
    /// Full-text search across emails using FTS5.
    #[tool(description = "Search emails using full-text search across subject, sender and body. Supports SQLite FTS5 syntax (AND, OR, NOT, prefix*). Returns matching email headers with id, subject, from, to, date, snippet, read status and labels.")]
    async fn search_emails(
        &self,
        #[tool(param)] params: SearchEmailsParams,
    ) -> Result<Content, rmcp::Error> {
        let limit = params.limit.unwrap_or(25).min(100);
        let conn = self.db.lock().map_err(|e| {
            rmcp::Error::internal_error(format!("DB lock error: {}", e), None)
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
            .map_err(|e| rmcp::Error::internal_error(format!("SQL prepare: {}", e), None))?;

        let rows = stmt
            .query_map(rusqlite::params![params.query, limit], |row| {
                row_to_json(row)
            })
            .map_err(|e| rmcp::Error::internal_error(format!("SQL query: {}", e), None))?;

        let results: Vec<serde_json::Value> = rows.filter_map(|r| r.ok()).collect();
        let json = serde_json::to_string_pretty(&results).unwrap_or_default();

        Ok(Content::text(json))
    }

    /// Search emails by individual fields (subject, sender, recipient, body) with
    /// case-insensitive substring matching.
    #[tool(description = "Search emails by specific fields: subject, sender, recipient, and/or body text. All filters use case-insensitive substring matching and are combined with AND logic. Returns email headers.")]
    async fn search_emails_by_field(
        &self,
        #[tool(param)] params: SearchByFieldParams,
    ) -> Result<Content, rmcp::Error> {
        let limit = params.limit.unwrap_or(25).min(100);
        let conn = self.db.lock().map_err(|e| {
            rmcp::Error::internal_error(format!("DB lock error: {}", e), None)
        })?;

        let mut conditions: Vec<String> = Vec::new();
        let mut bind_values: Vec<String> = Vec::new();

        if let Some(ref subject) = params.subject {
            conditions.push(format!("subject LIKE ?{}", bind_values.len() + 1));
            bind_values.push(format!("%{}%", subject));
        }
        if let Some(ref sender) = params.sender {
            conditions.push(format!("from_address LIKE ?{}", bind_values.len() + 1));
            bind_values.push(format!("%{}%", sender));
        }
        if let Some(ref recipient) = params.recipient {
            conditions.push(format!("to_address LIKE ?{}", bind_values.len() + 1));
            bind_values.push(format!("%{}%", recipient));
        }
        if let Some(ref body) = params.body {
            conditions.push(format!("body_text LIKE ?{}", bind_values.len() + 1));
            bind_values.push(format!("%{}%", body));
        }

        if conditions.is_empty() {
            return Err(rmcp::Error::invalid_params(
                "At least one search field (subject, sender, recipient, body) must be provided",
                None,
            ));
        }

        let where_clause = conditions.join(" AND ");
        let sql = format!(
            "SELECT id, thread_id, subject, from_address, to_address,
                    date, snippet, is_read, labels_json
             FROM emails
             WHERE {}
             ORDER BY date DESC
             LIMIT ?{}",
            where_clause,
            bind_values.len() + 1
        );

        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| rmcp::Error::internal_error(format!("SQL prepare: {}", e), None))?;

        // Build dynamic parameter list
        let mut all_params: Vec<Box<dyn rusqlite::ToSql>> = bind_values
            .iter()
            .map(|v| Box::new(v.clone()) as Box<dyn rusqlite::ToSql>)
            .collect();
        all_params.push(Box::new(limit));

        let param_refs: Vec<&dyn rusqlite::ToSql> = all_params.iter().map(|p| p.as_ref()).collect();

        let rows = stmt
            .query_map(param_refs.as_slice(), |row| row_to_json(row))
            .map_err(|e| rmcp::Error::internal_error(format!("SQL query: {}", e), None))?;

        let results: Vec<serde_json::Value> = rows.filter_map(|r| r.ok()).collect();
        let json = serde_json::to_string_pretty(&results).unwrap_or_default();

        Ok(Content::text(json))
    }

    /// Get full details for a single email by ID.
    #[tool(description = "Get full email details by message ID, including subject, sender, recipients, body text, HTML body, labels and attachments.")]
    async fn get_email(
        &self,
        #[tool(param)] params: GetEmailParams,
    ) -> Result<Content, rmcp::Error> {
        let conn = self.db.lock().map_err(|e| {
            rmcp::Error::internal_error(format!("DB lock error: {}", e), None)
        })?;

        let mut stmt = conn
            .prepare(
                "SELECT id, thread_id, subject, from_address, to_address,
                        date, snippet, body_html, body_text, labels_json
                 FROM emails WHERE id = ?1",
            )
            .map_err(|e| rmcp::Error::internal_error(format!("SQL prepare: {}", e), None))?;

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
            .map_err(|e| rmcp::Error::internal_error(format!("SQL query: {}", e), None))?;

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
                return Err(rmcp::Error::internal_error(
                    format!("Row read error: {}", e),
                    None,
                ));
            }
            None => {
                return Ok(Content::text(format!(
                    "No email found with id '{}'",
                    params.id
                )));
            }
        };

        let json = serde_json::to_string_pretty(&email).unwrap_or_default();
        Ok(Content::text(json))
    }

    /// List emails, optionally filtered by label, with pagination.
    #[tool(description = "List emails with optional label filter (INBOX, SENT, STARRED, UNREAD, etc.) and pagination. Returns email headers sorted by date descending.")]
    async fn list_emails(
        &self,
        #[tool(param)] params: ListEmailsParams,
    ) -> Result<Content, rmcp::Error> {
        let limit = params.limit.unwrap_or(25).min(200);
        let offset = params.offset.unwrap_or(0);
        let conn = self.db.lock().map_err(|e| {
            rmcp::Error::internal_error(format!("DB lock error: {}", e), None)
        })?;

        let (sql, has_label) = if params.label.is_some() {
            (
                "SELECT id, thread_id, subject, from_address, to_address,
                        date, snippet, is_read, labels_json
                 FROM emails
                 WHERE EXISTS (SELECT 1 FROM json_each(labels_json) WHERE value = ?1)
                 ORDER BY date DESC LIMIT ?2 OFFSET ?3"
                    .to_string(),
                true,
            )
        } else {
            (
                "SELECT id, thread_id, subject, from_address, to_address,
                        date, snippet, is_read, labels_json
                 FROM emails
                 ORDER BY date DESC LIMIT ?1 OFFSET ?2"
                    .to_string(),
                false,
            )
        };

        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| rmcp::Error::internal_error(format!("SQL prepare: {}", e), None))?;

        let rows = if has_label {
            stmt.query_map(
                rusqlite::params![params.label.as_ref().unwrap(), limit, offset],
                |row| row_to_json(row),
            )
        } else {
            stmt.query_map(rusqlite::params![limit, offset], |row| row_to_json(row))
        }
        .map_err(|e| rmcp::Error::internal_error(format!("SQL query: {}", e), None))?;

        let results: Vec<serde_json::Value> = rows.filter_map(|r| r.ok()).collect();
        let json = serde_json::to_string_pretty(&results).unwrap_or_default();

        Ok(Content::text(json))
    }

    /// List all labels with their message counts.
    #[tool(description = "List all Gmail labels with unread and total message counts.")]
    async fn list_labels(&self) -> Result<Content, rmcp::Error> {
        let conn = self.db.lock().map_err(|e| {
            rmcp::Error::internal_error(format!("DB lock error: {}", e), None)
        })?;

        let mut stmt = conn
            .prepare(
                "SELECT id, name, label_type, unread_messages, total_messages
                 FROM labels ORDER BY name ASC",
            )
            .map_err(|e| rmcp::Error::internal_error(format!("SQL prepare: {}", e), None))?;

        let rows = stmt
            .query_map([], |row| {
                Ok(serde_json::json!({
                    "id": row.get::<_, String>(0)?,
                    "name": row.get::<_, String>(1)?,
                    "label_type": row.get::<_, String>(2)?,
                    "unread_messages": row.get::<_, i32>(3)?,
                    "total_messages": row.get::<_, i32>(4)?,
                }))
            })
            .map_err(|e| rmcp::Error::internal_error(format!("SQL query: {}", e), None))?;

        let results: Vec<serde_json::Value> = rows.filter_map(|r| r.ok()).collect();
        let json = serde_json::to_string_pretty(&results).unwrap_or_default();

        Ok(Content::text(json))
    }

    /// Execute a read-only SQL query against the database.
    #[tool(description = "Execute a read-only SQL query against the ragamail database. Tables: emails, labels, attachments, sync_state, email_search (FTS5). Returns JSON array of result rows.")]
    async fn execute_sql(
        &self,
        #[tool(param)] params: ExecuteSqlParams,
    ) -> Result<Content, rmcp::Error> {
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
            return Err(rmcp::Error::invalid_params(
                "Only read-only (SELECT) queries are allowed",
                None,
            ));
        }

        let conn = self.db.lock().map_err(|e| {
            rmcp::Error::internal_error(format!("DB lock error: {}", e), None)
        })?;

        let mut stmt = conn
            .prepare(sql)
            .map_err(|e| rmcp::Error::internal_error(format!("SQL prepare: {}", e), None))?;

        let column_names: Vec<String> = stmt.column_names().iter().map(|s| s.to_string()).collect();
        let column_count = stmt.column_count();

        let mut rows_cursor = stmt
            .query([])
            .map_err(|e| rmcp::Error::internal_error(format!("SQL query: {}", e), None))?;

        let mut results = Vec::new();
        while let Some(row) = rows_cursor
            .next()
            .map_err(|e| rmcp::Error::internal_error(format!("Row read: {}", e), None))?
        {
            let mut row_map = serde_json::Map::new();
            for i in 0..column_count {
                let val = row
                    .get_ref(i)
                    .map_err(|e| rmcp::Error::internal_error(format!("Column read: {}", e), None))?;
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

        let output = serde_json::json!({
            "columns": column_names,
            "row_count": results.len(),
            "rows": results,
        });
        let json = serde_json::to_string_pretty(&output).unwrap_or_default();

        Ok(Content::text(json))
    }
}

// ──────────────────────────────────────────────────────────────────────────────
// ServerHandler – provides server metadata
// ──────────────────────────────────────────────────────────────────────────────

#[tool_handler]
impl ServerHandler for RagamailMcp {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            instructions: Some(
                "Ragamail MCP server.  Provides tools to search and query emails \
                 stored in the local ragamail SQLite database.  Use search_emails for \
                 full-text search, search_emails_by_field for targeted field searches, \
                 get_email for full message details, list_emails to browse by label, \
                 list_labels for available labels, and execute_sql for custom queries."
                    .into(),
            ),
            ..ServerInfo::new("ragamail-mcp", "0.1.0")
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
