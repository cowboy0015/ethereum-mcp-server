use dotenv::dotenv;
use anyhow::Result;
use ethereum_mcp_server::{config::Config, McpServer};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let log_file = tracing_appender::rolling::daily("logs", "ethereum.log");
    let (non_blocking, _guard) = tracing_appender::non_blocking(log_file);
    
    // Initialize tracing
    tracing_subscriber::fmt()
        // .with_writer(std::io::stderr)
        .with_writer(non_blocking)
        .with_file(true)
        .with_line_number(true)
        .with_target(false) // For security, going to hide module path in log files
        .with_ansi(false)
        .with_max_level(tracing::Level::INFO) // Only log events at INFO-level and above
        .init();
    tracing::info!("Ethereum Mcp Server starting...");
    run_server().await?;
    
    Ok(())
}

async fn run_server() -> Result<()> {
    dotenv().ok();
    let config = Config::from_env()?;

    let server = McpServer::new(config).await?;
    server.run().await?;
    Ok(())
}