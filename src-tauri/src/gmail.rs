use crate::auth::AuthManager;
use crate::types::{AttachmentMeta, EmailDetail, MailLabel};
use base64::Engine;
use mail_parser::{Address, MimeHeaders};
use reqwest::Client;
use std::panic::{catch_unwind, AssertUnwindSafe};
use serde::Deserialize;
use std::fs::OpenOptions;
use std::io::Write;

pub struct GmailClient;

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

#[derive(Deserialize)]
struct GmailLabelsResponse {
    labels: Vec<GmailLabelApi>,
}

#[derive(Deserialize)]
struct GmailLabelApi {
    id: String,
    name: String,
    #[serde(rename = "type")]
    label_type: String,
    #[serde(rename = "messagesUnread")]
    messages_unread: Option<i32>,
    #[serde(rename = "messagesTotal")]
    messages_total: Option<i32>,
}

#[derive(Deserialize)]
struct GmailMessagesListResponse {
    messages: Option<Vec<GmailMessageSummary>>,
    #[serde(rename = "nextPageToken")]
    next_page_token: Option<String>,
}

#[derive(Deserialize)]
struct GmailMessageSummary {
    id: String,
    #[serde(rename = "threadId")]
    thread_id: String,
}

#[derive(Deserialize)]
struct GmailMessageRawResponse {
    id: String,
    #[serde(rename = "threadId")]
    thread_id: String,
    #[serde(rename = "labelIds")]
    label_ids: Option<Vec<String>>,
    raw: String, // Base64url encoded raw email
}

impl GmailClient {
    pub async fn fetch_labels() -> Result<Vec<MailLabel>, String> {
        let token = AuthManager::get_access_token().await?;
        let client = Client::new();

        let res = client
            .get("https://gmail.googleapis.com/gmail/v1/users/me/labels")
            .bearer_auth(token)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        let status = res.status();
        if !status.is_success() {
            let err_body = res.text().await.unwrap_or_default();
            debug_log(&format!("[gmail] fetch_labels failed: status={}, body={}", status, err_body));
            return Err(format!("Gmail Labels API error: {} - {}", status, err_body));
        }

        let body: GmailLabelsResponse = res.json().await.map_err(|e| e.to_string())?;
        debug_log(&format!("[gmail] fetch_labels returned {} labels", body.labels.len()));
        
        let mut labels = Vec::new();
        for lbl in body.labels {
            labels.push(MailLabel {
                id: lbl.id,
                name: lbl.name,
                label_type: lbl.label_type,
                unread_messages: lbl.messages_unread.unwrap_or(0),
                total_messages: lbl.messages_total.unwrap_or(0),
            });
        }

        Ok(labels)
    }

    pub async fn fetch_messages_list(
        q: Option<&str>,
        max_results: Option<u32>,
        page_token: Option<&str>,
    ) -> Result<(Vec<(String, String)>, Option<String>), String> {
        let token = AuthManager::get_access_token().await?;
        let client = Client::new();

        let mut url = "https://gmail.googleapis.com/gmail/v1/users/me/messages".to_string();
        let mut params = Vec::new();

        if let Some(query_str) = q {
            params.push(format!("q={}", urlencoding::encode(query_str)));
        }
        if let Some(max) = max_results {
            params.push(format!("maxResults={}", max));
        }
        if let Some(page) = page_token {
            params.push(format!("pageToken={}", page));
        }

        if !params.is_empty() {
            url.push_str("?");
            url.push_str(&params.join("&"));
        }

        let res = client
            .get(&url)
            .bearer_auth(token)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !res.status().is_success() {
            return Err(format!("Gmail List API error: {}", res.status()));
        }

        let body_text = res.text().await.map_err(|e| e.to_string())?;
        debug_log(&format!("[gmail] fetch_messages_list raw response (first 500 chars): {}", &body_text[..body_text.len().min(500)]));
        let body: GmailMessagesListResponse = serde_json::from_str(&body_text).map_err(|e| format!("Failed to parse list response: {}. Body: {}", e, body_text))?;
        
        let mut messages = Vec::new();
        if let Some(list) = body.messages {
            for m in list {
                messages.push((m.id, m.thread_id));
            }
        }

        debug_log(&format!("[gmail] fetch_messages_list parsed: {} messages, nextPageToken={:?}", messages.len(), body.next_page_token));
        Ok((messages, body.next_page_token))
    }

    pub async fn fetch_message_details(id: &str) -> Result<EmailDetail, String> {
        let token = AuthManager::get_access_token().await?;
        let client = Client::new();

        let url = format!("https://gmail.googleapis.com/gmail/v1/users/me/messages/{}?format=raw", id);
        let res = client
            .get(&url)
            .bearer_auth(token)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !res.status().is_success() {
            return Err(format!("Gmail Get API error for message {}: {}", id, res.status()));
        }

        let body: GmailMessageRawResponse = res.json().await.map_err(|e| e.to_string())?;
        
        // Decode base64url-encoded raw email
        let raw_bytes = base64::engine::general_purpose::URL_SAFE
            .decode(body.raw.trim())
            .map_err(|e| format!("Base64 decode failed for message {}: {}", id, e))?;

        // Parse MIME email structure and extract fields (wrapped in catch_unwind
        // because mail-parser can panic on some malformed emails)
        let msg_id = body.id.clone();
        let msg_id_for_log = msg_id.clone();
        let msg_thread_id = body.thread_id.clone();
        let labels = body.label_ids.unwrap_or_default();

        let result = catch_unwind(AssertUnwindSafe(|| -> Result<EmailDetail, String> {
            let parser = mail_parser::MessageParser::new();
            let message = parser.parse(&raw_bytes)
                .ok_or_else(|| format!("Failed to parse raw RFC 2822 email: {}", msg_id))?;

            let subject = message.subject().unwrap_or("No Subject").to_string();
            let from_address = Self::parse_address(message.from());
            let to_address = Self::parse_address(message.to());
            let date_ms = message.date().map(|d| d.to_timestamp() as i64).unwrap_or(0);
            
            // Extract plain text snippet
            let snippet = message.body_text(0)
                .map(|text| {
                    let trimmed = text.trim();
                    if trimmed.len() > 150 {
                        format!("{}...", &trimmed[..150])
                    } else {
                        trimmed.to_string()
                    }
                })
                .unwrap_or_else(|| "No snippet available".to_string());

            // Extract full bodies
            let body_html = message.body_html(0).map(|html| html.to_string());
            let body_text = message.body_text(0).map(|text| text.to_string());

            // Extract attachments
            let mut attachments = Vec::new();
            for (idx, part) in message.attachments().enumerate() {
                let filename = part.attachment_name().unwrap_or("unnamed_attachment").to_string();
                let mime_type = part.content_type().map(|c| {
                    if let Some(sub) = c.subtype() {
                        format!("{}/{}", c.ctype(), sub)
                    } else {
                        c.ctype().to_string()
                    }
                }).unwrap_or_else(|| "application/octet-stream".to_string());
                let size = part.contents().len();
                
                // Generate a unique attachment ID using message ID + index + content-id/filename
                let part_id = part.content_id().unwrap_or(&filename).to_string();

                attachments.push(AttachmentMeta {
                    id: format!("{}_{}_{}", msg_id, idx, part_id),
                    filename,
                    mime_type,
                    size,
                });
            }

            Ok(EmailDetail {
                id: msg_id,
                thread_id: msg_thread_id,
                subject,
                from_address,
                to_address,
                date: date_ms,
                snippet,
                body_html,
                body_text,
                labels,
                attachments,
            })
        }));

        match result {
            Ok(Ok(detail)) => {
                debug_log(&format!("[gmail] fetch_message_details: successfully parsed msg {}", msg_id_for_log));
                Ok(detail)
            }
            Ok(Err(e)) => {
                debug_log(&format!("[gmail] fetch_message_details: parse error for msg {}: {}", msg_id_for_log, e));
                Err(e)
            }
            Err(panic_err) => {
                let panic_msg = panic_err
                    .downcast_ref::<&str>()
                    .map(|s| s.to_string())
                    .or_else(|| panic_err.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "unknown cause".to_string());
                Err(format!("Panic while processing email {}: {}", id, panic_msg))
            }
        }
    }

    pub async fn send_email(to: &str, subject: &str, body: &str) -> Result<(), String> {
        let token = AuthManager::get_access_token().await?;
        let from_email = AuthManager::get_email_address()?
            .ok_or_else(|| "No authenticated email found".to_string())?;

        let client = Client::new();

        // Construct simple MIME content
        let mime_raw = format!(
            "From: <{}>\r\n\
             To: {}\r\n\
             Subject: {}\r\n\
             Content-Type: text/html; charset=utf-8\r\n\r\n\
             {}",
            from_email, to, subject, body
        );

        // Encode as base64url (no padding)
        let encoded_raw = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(mime_raw.as_bytes());

        let payload = serde_json::json!({
            "raw": encoded_raw
        });

        let res = client
            .post("https://gmail.googleapis.com/gmail/v1/users/me/messages/send")
            .bearer_auth(token)
            .json(&payload)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !res.status().is_success() {
            let err_text = res.text().await.unwrap_or_default();
            return Err(format!("Gmail Send API error: {}", err_text));
        }

        Ok(())
    }

    fn parse_address(val: Option<&Address<'_>>) -> String {
        match val {
            Some(addr) => {
                addr.iter()
                    .map(|a| {
                        let email = a.address.as_ref().map(|s| s.to_string()).unwrap_or_default();
                        if let Some(name) = &a.name {
                            format!("\"{}\" <{}>", name, email)
                        } else {
                            email
                        }
                    })
                    .collect::<Vec<String>>()
                    .join(", ")
            }
            None => "Unknown".to_string(),
        }
    }
}
