use mcp_eth_server::{config::AppConfig, mcp::McpServer};

#[tokio::main(flavor = "multi_thread")]
async fn main() -> anyhow::Result<()> {
    // Initialize tracing
    // let filter = EnvFilter::try_from_default_env()
    //     .unwrap_or_else(|_| EnvFilter::new("info,mcp_eth_server=debug"));
    // fmt().with_env_filter(filter).init();
    
    // Print banner
    eprintln!("🚀 MCP Ethereum Server v0.5.0");
    eprintln!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    
    // Load configuration from YAML file
    let cfg = AppConfig::load()?;
    
    eprintln!("✅ Configuration loaded successfully");
    eprintln!("🌐 Chain ID: {}", cfg.chain_id);
    eprintln!("🔗 RPC: {}", cfg.rpc_url);
    eprintln!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━\n");
    
    // Create the MCP server (wraps EthServer)
    let mut server = McpServer::new(cfg).await?;
    server.run_http().await
}
