use rmcp::ServiceExt;
use rusqlite::Connection;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

mod tools;

/// Shared state for the MCP server.
#[derive(Clone)]
pub struct RagamailMcp {
    pub db: Arc<Mutex<Connection>>,
}

impl RagamailMcp {
    pub fn new(db_path: PathBuf) -> Result<Self, Box<dyn std::error::Error>> {
        let conn = Connection::open(&db_path)?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;
        
        // Ensure mcp_logs table exists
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

        Ok(Self {
            db: Arc::new(Mutex::new(conn)),
        })
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // All logging MUST go to stderr – stdout is the MCP JSON-RPC transport.
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "ragamail_mcp=info".into()),
        )
        .init();

    // Resolve the database path (same location the Tauri app uses).
    let db_path = resolve_db_path()?;
    tracing::info!("Opening database at {}", db_path.display());

    let server = RagamailMcp::new(db_path)?;

    // Serve over stdio
    let transport = rmcp::transport::io::stdio();
    let _server_handle = server.serve(transport).await?;
    // Keep the server running until the client closes the transport.
    _server_handle.waiting().await?;

    Ok(())
}

/// Locate the ragamail SQLite database.
/// Priority:
///   1. RAG_DB_PATH environment variable
///   2. Default Tauri app-data location
fn resolve_db_path() -> Result<PathBuf, Box<dyn std::error::Error>> {
    if let Ok(path) = std::env::var("RAG_DB_PATH") {
        return Ok(PathBuf::from(path));
    }

    // Tauri on Windows stores data in %APPDATA%/<bundle-identifier>
    // On Linux: ~/.local/share/<bundle-identifier>
    // On macOS: ~/Library/Application Support/<bundle-identifier>
    let data_dir = dirs::data_dir()
        .or_else(|| dirs::config_dir())
        .ok_or("Could not determine app data directory")?;

    // The Tauri bundle identifier defaults to the package name
    let db_path = data_dir.join("com.ragamail.app").join("ragamail.db");

    if !db_path.exists() {
        return Err(format!(
            "Database not found at {}. Set RAG_DB_PATH env var to point to your ragamail.db.",
            db_path.display()
        )
        .into());
    }

    Ok(db_path)
}
