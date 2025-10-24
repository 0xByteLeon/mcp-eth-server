use rmcp::transport::{streamable_http_server::session::local::LocalSessionManager, StreamableHttpService};
use tracing::info;
use tracing_subscriber::{
    layer::SubscriberExt,
    util::SubscriberInitExt,
};
use crate::{config::AppConfig, EthServer};

pub struct McpServer { 
    eth_server: EthServer,
}

impl McpServer {
    pub async fn new(cfg: AppConfig) -> anyhow::Result<Self> { 
        Ok(Self { 
            eth_server: EthServer::new(cfg),
        }) 
    }

    /// Run HTTP server using rmcp StreamableHttpService
    pub async fn run_http(&mut self) -> anyhow::Result<()> {
        tracing_subscriber::registry()
            .with(
                tracing_subscriber::EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| "debug".to_string().into()),
            )
            .with(tracing_subscriber::fmt::layer())
            .init();

        let eth_server = self.eth_server.clone();
        let service = StreamableHttpService::new(
            move || Ok(eth_server.clone()),
            LocalSessionManager::default().into(),
            Default::default(),
        );

        let router = axum::Router::new().nest_service("/mcp", service);
        let port = self.eth_server.cfg().http_port.unwrap_or(3000);
        let tcp_listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{}", port)).await?;
        
        info!("Starting HTTP server on port {}", port);
        
        let _ = axum::serve(tcp_listener, router)
            .with_graceful_shutdown(async { tokio::signal::ctrl_c().await.unwrap() })
            .await;
        Ok(())
    }

    /// Run stdio server using rmcp transport
    pub async fn run_stdio(&mut self) -> anyhow::Result<()> {
        use rmcp::ServiceExt;
        
        info!("Starting stdio server");
        
        // Use rmcp service directly with EthServer
        let service = self.eth_server.clone()
            .serve(rmcp::transport::io::stdio())
            .await?;
        
        service.waiting().await?;
        Ok(())
    }
}
