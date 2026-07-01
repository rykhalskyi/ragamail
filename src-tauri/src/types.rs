use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Account {
    pub email: String,
    pub name: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MailLabel {
    pub id: String,
    pub name: String,
    pub label_type: String, // "system" or "user"
    pub unread_messages: i32,
    pub total_messages: i32,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EmailHeader {
    pub id: String,
    pub thread_id: String,
    pub subject: String,
    pub from_address: String,
    pub to_address: String,
    pub date: i64, // Epoch milliseconds
    pub snippet: String,
    pub is_read: bool,
    pub labels: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EmailDetail {
    pub id: String,
    pub thread_id: String,
    pub subject: String,
    pub from_address: String,
    pub to_address: String,
    pub date: i64,
    pub snippet: String,
    pub body_html: Option<String>,
    pub body_text: Option<String>,
    pub labels: Vec<String>,
    pub attachments: Vec<AttachmentMeta>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AttachmentMeta {
    pub id: String,
    pub filename: String,
    pub mime_type: String,
    pub size: usize,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ThreadHeader {
    pub id: String,
    pub snippet: String,
    pub last_message_date: i64,
    pub message_count: usize,
    pub is_unread: bool,
    pub subject: String,
    pub participants: Vec<String>, // list of "From" headers in the thread
    pub labels: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SyncStatus {
    pub syncing: bool,
    pub status: String,
    pub progress: f32, // 0.0 to 1.0
}
