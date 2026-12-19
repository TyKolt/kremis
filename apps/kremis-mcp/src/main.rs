//! # Kremis MCP Server
//!
//! Entry point for the MCP (Model Context Protocol) bridge to Kremis.
//!
//! Configuration is loaded from `kremis.toml` (if present), with environment
//! variables as overrides:
//! - `KREMIS_URL`        — URL of a Kremis server you run yourself. When unset,
//!   the bridge finds or starts the server for `KREMIS_DATABASE` on its own.
//! - `KREMIS_DATABASE`   — Database to serve when `KREMIS_URL` is unset
//!   (default: `.kremis/kremis.db` in the home directory)
//! - `KREMIS_BIN`        — `kremis` binary used to start that server
//!   (default: the one next to `kremis-mcp`, else `kremis` from `PATH`)
//! - `KREMIS_API_KEY`    — Optional Bearer token for authentication
//! - `KREMIS_LOG_FORMAT` — Log format: `"text"` (default) or `"json"`
//!
//! Communicates with AI clients (Claude, GPT) via MCP over stdio,
//! and forwards requests to the Kremis HTTP API.

mod client;
mod config;
mod launcher;
mod server;

use client::{KremisClient, Target};
use config::McpAppConfig;
use launcher::Launcher;
use rmcp::{ServiceExt, transport::stdio};
use server::KremisMcp;
use std::path::PathBuf;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Load configuration: kremis.toml → env var overrides → defaults.
    let (cfg, config_report) = McpAppConfig::load();

    // Logging to stderr only — stdout is reserved for MCP stdio transport.
    match cfg.logging.format.as_str() {
        "json" => {
            tracing_subscriber::fmt()
                .with_writer(std::io::stderr)
                .with_ansi(false)
                .json()
                .init();
        }
        _ => {
            tracing_subscriber::fmt()
                .with_writer(std::io::stderr)
                .with_ansi(false)
                .init();
        }
    }

    tracing::info!(
        toml = config_report.toml_loaded,
        env_overrides = ?config_report.env_overrides,
        "configuration loaded"
    );

    let target = match cfg.mcp.url {
        Some(url) => {
            tracing::info!("Kremis MCP server starting, target: {url}");
            Target::Fixed(url)
        }
        None => {
            let database = match cfg.mcp.database {
                Some(path) => PathBuf::from(path),
                None => launcher::default_database()
                    .ok_or("cannot find the home directory: set KREMIS_DATABASE, or KREMIS_URL")?,
            };
            // The server is started from this directory too, but an absolute
            // path keeps the endpoint file and the logs unambiguous.
            let database = std::path::absolute(&database).unwrap_or(database);
            let bin = cfg
                .mcp
                .bin
                .map(PathBuf::from)
                .unwrap_or_else(launcher::default_bin);
            let launcher = Launcher::new(database, bin);
            tracing::info!(
                "Kremis MCP server starting, database: {} (server started on first use)",
                launcher.database().display()
            );
            Target::Auto(launcher)
        }
    };

    let client = KremisClient::new(target, cfg.security.api_key);
    let mcp = KremisMcp::new(client);

    let service = mcp.serve(stdio()).await.inspect_err(|e| {
        tracing::error!("MCP serve error: {:?}", e);
    })?;

    service.waiting().await?;
    Ok(())
}
