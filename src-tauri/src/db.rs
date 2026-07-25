use crate::types::{AttachmentMeta, EmailDetail, EmailHeader, MailLabel};
use rusqlite::{params, Connection, Result};
use std::path::Path;

pub struct Db {
    // For convenience, we can wrap Connection or open/close connection on-demand,
    // or pass Connection references. We will design functions that accept a connection.
}

impl Db {
    pub fn init<P: AsRef<Path>>(path: P) -> Result<Connection> {
        let conn = Connection::open(path)?;

        // Enable WAL mode for better concurrency in read/write desktop client environment
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;

        // Run migrations
        conn.execute(
            "CREATE TABLE IF NOT EXISTS accounts (
                email TEXT PRIMARY KEY,
                name TEXT
            );",
            [],
        )?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS labels (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                label_type TEXT NOT NULL,
                unread_messages INTEGER NOT NULL DEFAULT 0,
                total_messages INTEGER NOT NULL DEFAULT 0
            );",
            [],
        )?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS emails (
                id TEXT PRIMARY KEY,
                thread_id TEXT NOT NULL,
                subject TEXT NOT NULL,
                from_address TEXT NOT NULL,
                to_address TEXT NOT NULL,
                date INTEGER NOT NULL,
                snippet TEXT NOT NULL,
                body_html TEXT,
                body_text TEXT,
                is_read INTEGER NOT NULL DEFAULT 0,
                labels_json TEXT NOT NULL
            );",
            [],
        )?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS attachments (
                id TEXT PRIMARY KEY,
                message_id TEXT NOT NULL,
                filename TEXT NOT NULL,
                mime_type TEXT NOT NULL,
                size INTEGER NOT NULL,
                FOREIGN KEY(message_id) REFERENCES emails(id) ON DELETE CASCADE
            );",
            [],
        )?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS sync_state (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );",
            [],
        )?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS mcp_logs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp INTEGER NOT NULL,
                method TEXT NOT NULL,
                request TEXT NOT NULL,
                response TEXT,
                is_error INTEGER NOT NULL DEFAULT 0
            );",
            [],
        )?;

        // FTS5 Virtual Table for full-text search
        conn.execute(
            "CREATE VIRTUAL TABLE IF NOT EXISTS email_search USING fts5(
                id UNINDEXED,
                subject,
                from_address,
                body_text
            );",
            [],
        )?;

        // Setup FTS5 triggers
        conn.execute(
            "CREATE TRIGGER IF NOT EXISTS emails_ai AFTER INSERT ON emails BEGIN
                INSERT INTO email_search (id, subject, from_address, body_text)
                VALUES (new.id, new.subject, new.from_address, coalesce(new.body_text, ''));
            END;",
            [],
        )?;

        conn.execute(
            "CREATE TRIGGER IF NOT EXISTS emails_ad AFTER DELETE ON emails BEGIN
                DELETE FROM email_search WHERE id = old.id;
            END;",
            [],
        )?;

        conn.execute(
            "CREATE TRIGGER IF NOT EXISTS emails_au AFTER UPDATE ON emails BEGIN
                DELETE FROM email_search WHERE id = old.id;
                INSERT INTO email_search (id, subject, from_address, body_text)
                VALUES (new.id, new.subject, new.from_address, coalesce(new.body_text, ''));
            END;",
            [],
        )?;

        Ok(conn)
    }

    pub fn insert_email(conn: &Connection, email: &EmailDetail) -> Result<()> {
        let labels_str = serde_json::to_string(&email.labels).unwrap_or_else(|_| "[]".to_string());
        let is_read = if email.labels.iter().any(|l| l == "UNREAD") {
            0
        } else {
            1
        };

        conn.execute(
            "INSERT OR REPLACE INTO emails (id, thread_id, subject, from_address, to_address, date, snippet, body_html, body_text, is_read, labels_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                email.id,
                email.thread_id,
                email.subject,
                email.from_address,
                email.to_address,
                email.date,
                email.snippet,
                email.body_html,
                email.body_text,
                is_read,
                labels_str
            ],
        )?;

        // Clear existing attachments for this email
        conn.execute(
            "DELETE FROM attachments WHERE message_id = ?1",
            params![email.id],
        )?;

        // Insert attachments
        for att in &email.attachments {
            conn.execute(
                "INSERT INTO attachments (id, message_id, filename, mime_type, size)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    att.id,
                    email.id,
                    att.filename,
                    att.mime_type,
                    att.size as i64
                ],
            )?;
        }

        Ok(())
    }

    pub fn get_emails(
        conn: &Connection,
        label: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<EmailHeader>> {
        let mapper = |row: &rusqlite::Row<'_>| Self::row_to_email_header(row);

        let mut emails = Vec::new();
        if let Some(lbl) = label {
            let mut stmt = conn.prepare(
                "SELECT id, thread_id, subject, from_address, to_address, date, snippet, is_read, labels_json
                 FROM emails
                 WHERE EXISTS (SELECT 1 FROM json_each(labels_json) WHERE value = ?1)
                 ORDER BY date DESC LIMIT ?2 OFFSET ?3"
            )?;
            for email_res in stmt.query_map(params![lbl, limit, offset], mapper)? {
                emails.push(email_res?);
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT id, thread_id, subject, from_address, to_address, date, snippet, is_read, labels_json
                 FROM emails
                 ORDER BY date DESC LIMIT ?1 OFFSET ?2"
            )?;
            for email_res in stmt.query_map(params![limit, offset], mapper)? {
                emails.push(email_res?);
            }
        }
        Ok(emails)
    }

    pub fn get_email_detail(conn: &Connection, id: &str) -> Result<Option<EmailDetail>> {
        let mut stmt = conn.prepare(
            "SELECT id, thread_id, subject, from_address, to_address, date, snippet, body_html, body_text, labels_json
             FROM emails WHERE id = ?1",
        )?;

        let mut rows = stmt.query_map(params![id], |row| {
            let labels_json: String = row.get(9)?;
            let labels: Vec<String> = serde_json::from_str(&labels_json).unwrap_or_default();

            Ok(EmailDetail {
                id: row.get(0)?,
                thread_id: row.get(1)?,
                subject: row.get(2)?,
                from_address: row.get(3)?,
                to_address: row.get(4)?,
                date: row.get(5)?,
                snippet: row.get(6)?,
                body_html: row.get(7)?,
                body_text: row.get(8)?,
                labels,
                attachments: Vec::new(), // Populated below
            })
        })?;

        if let Some(email_res) = rows.next() {
            let mut email = email_res?;

            // Fetch attachments
            let mut att_stmt = conn.prepare(
                "SELECT id, filename, mime_type, size FROM attachments WHERE message_id = ?1",
            )?;
            let att_rows = att_stmt.query_map(params![id], |row| {
                Ok(AttachmentMeta {
                    id: row.get(0)?,
                    filename: row.get(1)?,
                    mime_type: row.get(2)?,
                    size: row.get(3)?,
                })
            })?;

            for att in att_rows {
                email.attachments.push(att?);
            }

            Ok(Some(email))
        } else {
            Ok(None)
        }
    }

    pub fn search_emails(conn: &Connection, search_query: &str) -> Result<Vec<EmailHeader>> {
        // Query utilizing FTS5 match
        let mut stmt = conn.prepare(
            "SELECT e.id, e.thread_id, e.subject, e.from_address, e.to_address, e.date, e.snippet, e.is_read, e.labels_json 
             FROM emails e
             JOIN email_search s ON e.id = s.id
             WHERE email_search MATCH ?1
             ORDER BY rank, e.date DESC LIMIT 50",
        )?;

        // For SQLite FTS5, clean query or simple search queries work
        let rows = stmt.query_map(params![search_query], |row| Self::row_to_email_header(row))?;

        let mut emails = Vec::new();
        for email_res in rows {
            emails.push(email_res?);
        }
        Ok(emails)
    }

    pub fn get_labels(conn: &Connection) -> Result<Vec<MailLabel>> {
        let mut stmt = conn.prepare(
            "SELECT id, name, label_type, unread_messages, total_messages FROM labels ORDER BY name ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(MailLabel {
                id: row.get(0)?,
                name: row.get(1)?,
                label_type: row.get(2)?,
                unread_messages: row.get(3)?,
                total_messages: row.get(4)?,
            })
        })?;

        let mut labels = Vec::new();
        for label_res in rows {
            labels.push(label_res?);
        }
        Ok(labels)
    }

    pub fn update_labels(conn: &Connection, labels: &[MailLabel]) -> Result<()> {
        for label in labels {
            conn.execute(
                "INSERT OR REPLACE INTO labels (id, name, label_type, unread_messages, total_messages)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    label.id,
                    label.name,
                    label.label_type,
                    label.unread_messages,
                    label.total_messages
                ],
            )?;
        }
        Ok(())
    }

    pub fn set_sync_state(conn: &Connection, key: &str, value: &str) -> Result<()> {
        conn.execute(
            "INSERT OR REPLACE INTO sync_state (key, value) VALUES (?1, ?2)",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn get_sync_state(conn: &Connection, key: &str) -> Result<Option<String>> {
        let mut stmt = conn.prepare("SELECT value FROM sync_state WHERE key = ?1")?;
        let mut rows = stmt.query_map(params![key], |row| row.get::<_, String>(0))?;
        if let Some(res) = rows.next() {
            Ok(Some(res?))
        } else {
            Ok(None)
        }
    }

    pub fn delete_all_emails(conn: &Connection) -> Result<()> {
        conn.execute("DELETE FROM emails", [])?;
        conn.execute("DELETE FROM attachments", [])?;
        conn.execute("DELETE FROM email_search", [])?;
        Ok(())
    }

    fn row_to_email_header(row: &rusqlite::Row) -> Result<EmailHeader> {
        let labels_json: String = row.get(8)?;
        let labels: Vec<String> = serde_json::from_str(&labels_json).unwrap_or_default();
        let is_read: i32 = row.get(7)?;

        Ok(EmailHeader {
            id: row.get(0)?,
            thread_id: row.get(1)?,
            subject: row.get(2)?,
            from_address: row.get(3)?,
            to_address: row.get(4)?,
            date: row.get(5)?,
            snippet: row.get(6)?,
            is_read: is_read != 0,
            labels,
        })
    }
}
