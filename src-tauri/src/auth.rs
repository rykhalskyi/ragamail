use keyring::Entry;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::OnceLock;
use url::Url;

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

// OAuth Creds - Loaded from Env or returned as configuration error
fn get_oauth_credentials() -> Result<(String, String), String> {
    let client_id = std::env::var("RAG_CLIENT_ID")
        .map_err(|_| "RAG_CLIENT_ID environment variable is not set. Please set it in your environment.".to_string())?;
    let client_secret = std::env::var("RAG_CLIENT_SECRET")
        .map_err(|_| "RAG_CLIENT_SECRET environment variable is not set. Please set it in your environment.".to_string())?;
    Ok((client_id, client_secret))
}

const KEYRING_SERVICE: &str = "ragamail";
const KEYRING_REFRESH_TOKEN_KEY: &str = "gmail_refresh_token";
const KEYRING_EMAIL_KEY: &str = "gmail_email_address";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenResponse {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_in: u64,
    pub scope: String,
    pub token_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserInfo {
    pub email: String,
    #[serde(rename = "email_verified")]
    pub verified_email: bool,
}

// Global active access token cache
pub static ACCESS_TOKEN: OnceLock<std::sync::Mutex<Option<String>>> = OnceLock::new();

fn get_token_cache() -> &'static std::sync::Mutex<Option<String>> {
    ACCESS_TOKEN.get_or_init(|| std::sync::Mutex::new(None))
}

pub struct AuthManager;

impl AuthManager {
    /// Save refresh token in system keyring
    pub fn save_refresh_token(token: &str) -> Result<(), String> {
        let entry = Entry::new(KEYRING_SERVICE, KEYRING_REFRESH_TOKEN_KEY)
            .map_err(|e| format!("Failed to initialize keyring entry: {}", e))?;
        entry.set_password(token)
            .map_err(|e| format!("Failed to save refresh token in keyring: {}", e))?;
        Ok(())
    }

    /// Retrieve refresh token from system keyring
    pub fn get_refresh_token() -> Result<Option<String>, String> {
        let entry = Entry::new(KEYRING_SERVICE, KEYRING_REFRESH_TOKEN_KEY)
            .map_err(|e| format!("Failed to initialize keyring entry: {}", e))?;
        match entry.get_password() {
            Ok(token) => Ok(Some(token)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(format!("Keyring error: {}", e)),
        }
    }

    pub fn delete_credentials() -> Result<(), String> {
        let entry_rt = Entry::new(KEYRING_SERVICE, KEYRING_REFRESH_TOKEN_KEY)
            .map_err(|e| format!("Failed to initialize keyring: {}", e))?;
        let _ = entry_rt.delete_credential();

        let entry_email = Entry::new(KEYRING_SERVICE, KEYRING_EMAIL_KEY)
            .map_err(|e| format!("Failed to initialize keyring: {}", e))?;
        let _ = entry_email.delete_credential();

        if let Ok(mut cache) = get_token_cache().lock() {
            *cache = None;
        }

        Ok(())
    }

    pub fn save_email_address(email: &str) -> Result<(), String> {
        let entry = Entry::new(KEYRING_SERVICE, KEYRING_EMAIL_KEY)
            .map_err(|e| format!("Failed to initialize keyring: {}", e))?;
        entry.set_password(email)
            .map_err(|e| format!("Failed to save email in keyring: {}", e))?;
        Ok(())
    }

    pub fn get_email_address() -> Result<Option<String>, String> {
        let entry = Entry::new(KEYRING_SERVICE, KEYRING_EMAIL_KEY)
            .map_err(|e| format!("Failed to initialize keyring: {}", e))?;
        match entry.get_password() {
            Ok(email) => Ok(Some(email)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(format!("Keyring error: {}", e)),
        }
    }

    /// Start a local server on a free port, open the user's browser, and wait for OAuth callback
    pub async fn start_oauth_flow(app_handle: tauri::AppHandle) -> Result<String, String> {
        let (client_id, _) = get_oauth_credentials()?;
        debug_log("[auth] start_oauth_flow: beginning OAuth flow");

        // Bind TCP listener to an ephemeral port
        let listener = TcpListener::bind("127.0.0.1:0")
            .map_err(|e| format!("Failed to bind loopback TCP listener: {}", e))?;
        let port = listener.local_addr().unwrap().port();
        let redirect_uri = format!("http://127.0.0.1:{}", port);

        // Build Google Authorization URL
        let scopes = "https://www.googleapis.com/auth/gmail.modify https://www.googleapis.com/auth/userinfo.email";
        let auth_url = format!(
            "https://accounts.google.com/o/oauth2/v2/auth?\
             client_id={}&\
             redirect_uri={}&\
             response_type=code&\
             scope={}&\
             access_type=offline&\
             prompt=consent",
            client_id,
            urlencoding::encode(&redirect_uri),
            urlencoding::encode(scopes)
        );
        debug_log(&format!("[auth] start_oauth_flow: auth URL (first 300 chars): {}", &auth_url[..auth_url.len().min(300)]));

        // Open user's browser using Tauri's opener plugin
        use tauri_plugin_opener::OpenerExt;
        app_handle.opener().open_url(&auth_url, None::<String>)
            .map_err(|e| format!("Failed to open browser: {}", e))?;

        // Await the connection and parse the authorization code
        let mut code = String::new();
        if let Ok((mut stream, _)) = listener.accept() {
            let mut buffer = [0; 1024];
            let bytes_read = stream.read(&mut buffer).map_err(|e| e.to_string())?;
            let request = String::from_utf8_lossy(&buffer[..bytes_read]);

            // Simple parser for GET /?code=xxx HTTP/1.1
            if let Some(first_line) = request.lines().next() {
                let parts: Vec<&str> = first_line.split_whitespace().collect();
                if parts.len() > 1 {
                    let path = parts[1];
                    let parsed_url = Url::parse(&format!("http://localhost{}", path)).map_err(|e| e.to_string())?;
                    let query: HashMap<_, _> = parsed_url.query_pairs().into_owned().collect();
                    if let Some(c) = query.get("code") {
                        code = c.clone();
                    }
                }
            }

            // Write HTML response back to browser
            let html_content = if !code.is_empty() {
                "<html><body style='font-family:sans-serif; text-align:center; padding-top: 50px;'>\
                 <h2 style='color:#10B981;'>Login Successful!</h2>\
                 <p>You can close this tab and return to the application.</p>\
                 </body></html>"
            } else {
                "<html><body style='font-family:sans-serif; text-align:center; padding-top: 50px;'>\
                 <h2 style='color:#EF4444;'>Login Failed</h2>\
                 <p>Could not extract the authorization code. Please try again.</p>\
                 </body></html>"
            };

            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                html_content.len(),
                html_content
            );
            let _ = stream.write_all(response.as_bytes());
            let _ = stream.flush();
        }

        if code.is_empty() {
            return Err("Authorization code was not received.".to_string());
        }

        // Exchange code for tokens
        let tokens = Self::exchange_code_for_tokens(&code, &redirect_uri).await?;
        
        // Save Refresh Token in Keyring
        if let Some(ref_token) = tokens.refresh_token {
            Self::save_refresh_token(&ref_token)?;
        } else {
            println!("Warning: No refresh token returned. User may have already approved permissions. Prompt consent was forced, but refresh token is missing.");
        }

        // Cache Access Token in memory
        if let Ok(mut cache) = get_token_cache().lock() {
            *cache = Some(tokens.access_token.clone());
        }

        // Fetch user email to verify identity and save it
        let email = Self::fetch_user_email(&tokens.access_token).await?;
        Self::save_email_address(&email)?;

        Ok(email)
    }

    async fn exchange_code_for_tokens(code: &str, redirect_uri: &str) -> Result<TokenResponse, String> {
        let (client_id, client_secret) = get_oauth_credentials()?;
        let client = Client::new();

        let mut params = HashMap::new();
        params.insert("client_id", client_id.as_str());
        params.insert("client_secret", client_secret.as_str());
        params.insert("code", code);
        params.insert("redirect_uri", redirect_uri);
        params.insert("grant_type", "authorization_code");

        let res = client
            .post("https://oauth2.googleapis.com/token")
            .form(&params)
            .send()
            .await
            .map_err(|e| format!("HTTP request error during token exchange: {}", e))?;

        if !res.status().is_success() {
            let err_text = res.text().await.unwrap_or_default();
            return Err(format!("Token exchange failed: {}", err_text));
        }

        let tokens: TokenResponse = res
            .json()
            .await
            .map_err(|e| format!("Failed to parse token response JSON: {}", e))?;

        debug_log(&format!("[auth] exchange_code_for_tokens: scopes='{}'", tokens.scope));
        debug_log(&format!("[auth] exchange_code_for_tokens: has refresh_token={}", tokens.refresh_token.is_some()));

        Ok(tokens)
    }

    /// Retrieve access token, refreshing if necessary
    pub async fn get_access_token() -> Result<String, String> {
        use std::time::Duration;

        // Return cached token if present
        if let Ok(cache) = get_token_cache().lock() {
            if let Some(tok) = &*cache {
                return Ok(tok.clone());
            }
        }
        debug_log("[auth] get_access_token: no cached token, need to refresh");

        // Refresh token since no cached token exists
        let refresh_token = match Self::get_refresh_token() {
            Ok(Some(tok)) => tok,
            Ok(None) => return Err("No user authenticated. Please log in first.".to_string()),
            Err(e) => return Err(format!("Keyring error reading refresh token: {}", e)),
        };
        debug_log("[auth] get_access_token: got refresh token from keyring");

        let (client_id, client_secret) = get_oauth_credentials()?;

        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .connect_timeout(Duration::from_secs(10))
            .build()
            .map_err(|e| format!("Failed to build HTTP client: {}", e))?;

        let mut params = HashMap::new();
        params.insert("client_id", client_id.as_str());
        params.insert("client_secret", client_secret.as_str());
        params.insert("refresh_token", refresh_token.as_str());
        params.insert("grant_type", "refresh_token");

        debug_log("[auth] get_access_token: posting to oauth2.googleapis.com/token");
        let res = client
            .post("https://oauth2.googleapis.com/token")
            .form(&params)
            .send()
            .await
            .map_err(|e| format!("HTTP request error during token refresh: {}", e))?;
        debug_log(&format!("[auth] get_access_token: got response status={}", res.status()));

        if !res.status().is_success() {
            let err_text = res.text().await.unwrap_or_default();
            return Err(format!("Token refresh failed: {}", err_text));
        }

        let tokens: TokenResponse = res
            .json()
            .await
            .map_err(|e| format!("Failed to parse refreshed token JSON: {}", e))?;
        debug_log(&format!("[auth] get_access_token: token refreshed, scope='{}'", tokens.scope));

        // Cache the newly retrieved access token
        if let Ok(mut cache) = get_token_cache().lock() {
            *cache = Some(tokens.access_token.clone());
        }

        Ok(tokens.access_token)
    }

    async fn fetch_user_email(access_token: &str) -> Result<String, String> {
        let client = Client::new();
        let res = client
            .get("https://www.googleapis.com/oauth2/v3/userinfo")
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| format!("UserInfo request failed: {}", e))?;

        if !res.status().is_success() {
            return Err(format!("Failed to retrieve UserInfo: {}", res.status()));
        }

        let body_text = res
            .text()
            .await
            .map_err(|e| format!("Failed to read UserInfo response body: {}", e))?;

        eprintln!("[auth] UserInfo raw response body: {}", body_text);

        let user_info: UserInfo = serde_json::from_str(&body_text)
            .map_err(|e| format!("Failed to parse UserInfo JSON. Body: {}. Error: {}", body_text, e))?;

        Ok(user_info.email)
    }
}
