use anyhow::{Context, Result};
use rmcp::{ServiceExt, transport::stdio};
use tracing_subscriber::EnvFilter;

use discord_mcp::client::{DEFAULT_DISCORD_API_BASE, DiscordClient};
use discord_mcp::server::DiscordMcpServer;

#[tokio::main]
async fn main() -> Result<()> {
    // Load optional .env file from current working directory (never fails if absent)
    let _ = dotenvy::dotenv();

    // CRITICAL for stdio MCP servers: route all logs strictly to stderr so stdout stays pure JSON-RPC
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .init();

    let token = std::env::var("DISCORD_BOT_TOKEN").context(
        "Missing DISCORD_BOT_TOKEN environment variable. Set it in your MCP host config or .env file.",
    )?;
    let base_url =
        std::env::var("DISCORD_API_BASE").unwrap_or_else(|_| DEFAULT_DISCORD_API_BASE.to_string());

    let client = DiscordClient::with_base_url(token, base_url)?;
    let server = DiscordMcpServer::new(client);

    tracing::info!(
        tool_count = server.tool_router.list_all().len(),
        "Starting discord-mcp server over stdio"
    );

    let service = server.serve(stdio()).await?;
    service.waiting().await?;
    Ok(())
}
