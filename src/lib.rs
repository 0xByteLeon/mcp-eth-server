pub mod config;
pub mod mcp;
pub mod rpc;
pub mod types;
pub mod tools {
    pub mod balance;
    pub mod price;
    pub mod swap;
    pub mod router;
}
pub mod uniswap {
    pub mod erc20;
    pub mod v2;
    pub mod v3;
}
// Re-export the main server type for convenience
pub use tools::router::EthServer;
