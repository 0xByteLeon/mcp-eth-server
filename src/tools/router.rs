use rmcp::{
    ErrorData as McpError, RoleServer, ServerHandler,
    handler::server::{
        router::{prompt::PromptRouter, tool::ToolRouter},
        wrapper::Parameters,
    },
    model::*,
    prompt_handler, prompt_router,
    service::RequestContext,
    tool, tool_handler, tool_router,
};

use crate::{
    config::AppConfig,
    tools,
    types::*,
};

/// Ethereum MCP Server
/// 
/// Provides tools for querying balances, token prices, and simulating swaps
/// on Ethereum using Uniswap V2/V3 and Chainlink oracles.
#[derive(Clone)]
pub struct EthServer {
    cfg: AppConfig,
    tool_router: ToolRouter<Self>,
    prompt_router: PromptRouter<Self>,
}

impl EthServer {
    pub fn new(cfg: AppConfig) -> Self {
        Self { 
            cfg,
            tool_router: Self::tool_router(),
            prompt_router: Self::prompt_router(),
        }
    }
    
    /// Get reference to the configuration
    pub fn cfg(&self) -> &AppConfig {
        &self.cfg
    }
}

// Tool Router - automatically generates tool registration and routing
#[tool_router]
impl EthServer {
    /// Get ETH or ERC20 token balance for an address
    /// 
    /// Queries on-chain balance data for the specified address.
    /// If no token address is provided, returns ETH balance.
    /// 
    /// Parameters:
    /// - address: Ethereum address (checksummed or lowercase, must start with 0x)
    /// - token: (Optional) ERC20 token contract address. If omitted, returns ETH balance
    /// 
    /// Returns:
    /// - address: The queried address
    /// - symbol: Token symbol (ETH, USDC, DAI, etc.)
    /// - decimals: Token decimal places (typically 18 for ETH, 6 for USDC)
    /// - raw: Raw balance value in wei (hex string 0x...)
    /// - value: Human-readable balance (formatted with correct decimals)
    /// 
    /// Example for ETH balance:
    /// Input: {"address": "0x1234..."}
    /// Output: {"symbol": "ETH", "decimals": 18, "value": "1.5"}
    /// 
    /// Example for ERC20 balance:
    /// Input: {"address": "0x1234...", "token": "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48"}
    /// Output: {"symbol": "USDC", "decimals": 6, "value": "1000.5"}
    #[tool(description = "Query ETH and ERC20 token balances for a given address. Supports both native ETH and ERC20 tokens with automatic symbol and decimal detection.")]
    async fn get_balance(
        &self,
        Parameters(input): Parameters<BalanceInput>,
    ) -> Result<CallToolResult, McpError> {
        match tools::balance::get_balance(&self.cfg, input).await {
            Ok(output) => {
                let json_str = serde_json::to_string_pretty(&output)
                    .unwrap_or_else(|_| "{}".to_string());
                Ok(CallToolResult::success(vec![Content::text(json_str)]))
            }
            Err(e) => {
                let error_msg = match e {
                    crate::types::ToolError::BadRequest(msg) => {
                        format!("Invalid input: {}. Please check that the address is a valid Ethereum address starting with 0x.", msg)
                    }
                    crate::types::ToolError::Rpc(msg) => {
                        format!("RPC error: {}. The RPC node may be unavailable or the request timed out.", msg)
                    }
                    crate::types::ToolError::Internal(msg) => {
                        format!("Internal error: {}", msg)
                    }
                };
                Ok(CallToolResult::error(vec![Content::text(error_msg)]))
            }
        }
    }

    /// Get current token price in USD or ETH
    /// 
    /// Fetches on-chain price via Uniswap V3 QuoterV2 and Chainlink ETH/USD oracle.
    /// Supports common token symbols (WETH, USDC, USDT, DAI) or contract addresses.
    /// 
    /// Parameters:
    /// - token: Token symbol (WETH, USDC, USDT, DAI) or contract address (0x...)
    /// - base: Price denomination - either "USD" or "ETH"
    /// 
    /// Returns:
    /// - price: Token price in the specified base currency
    /// - base: The denomination currency (USD or ETH)
    /// - route: DEX routing information including pool fees
    /// - sources: Price data sources (e.g., ["UniswapV3:QuoterV2", "Chainlink:ETH/USD"])
    /// - timestamp: Unix timestamp of the price data
    /// 
    /// Examples:
    /// 1. Get WETH price in USD:
    ///    Input: {"token": "WETH", "base": "USD"}
    ///    Output: {"price": "2500.50", "base": "USD", ...}
    /// 
    /// 2. Get token price by address:
    ///    Input: {"token": "0x1f9840a85d5aF5bf1D1762F925BDADdC4201F984", "base": "ETH"}
    ///    Output: {"price": "0.002", "base": "ETH", ...}
    /// 
    /// Note: For tokens not directly paired with ETH, the route may include multiple hops.
    /// USD prices use Chainlink oracle for accurate ETH/USD conversion.
    #[tool(description = "Get current token price in USD or ETH using Uniswap V3 pools and Chainlink oracles. Supports major tokens by symbol or any ERC20 by contract address.")]
    async fn get_token_price(
        &self,
        Parameters(input): Parameters<PriceInput>,
    ) -> Result<CallToolResult, McpError> {
        match tools::price::get_token_price(&self.cfg, input).await {
            Ok(output) => {
                let json_str = serde_json::to_string_pretty(&output)
                    .unwrap_or_else(|_| "{}".to_string());
                Ok(CallToolResult::success(vec![Content::text(json_str)]))
            }
            Err(e) => {
                let error_msg = match e {
                    crate::types::ToolError::BadRequest(msg) => {
                        format!("Invalid input: {}. Token must be a symbol (WETH, USDC, etc.) or contract address (0x...). Base must be 'USD' or 'ETH'.", msg)
                    }
                    crate::types::ToolError::Rpc(msg) => {
                        format!("Price feed error: {}. This could mean no liquidity pool exists for this token, or the oracle is unavailable.", msg)
                    }
                    crate::types::ToolError::Internal(msg) => {
                        format!("Internal error: {}", msg)
                    }
                };
                Ok(CallToolResult::error(vec![Content::text(error_msg)]))
            }
        }
    }

    /// Simulate a token swap on Uniswap V3
    /// 
    /// Constructs a real Uniswap V3 swap transaction and simulates it using eth_call.
    /// Returns estimated output amount, gas costs, and approval requirements.
    /// **IMPORTANT: This is a SIMULATION ONLY - NO tokens are actually swapped.**
    /// 
    /// Parameters:
    /// - from_token: Source token symbol or contract address
    /// - to_token: Destination token symbol or contract address
    /// - amount_in: Amount to swap (human-readable, e.g., "1.5" for 1.5 tokens)
    /// - slippage_bps: (Optional) Slippage tolerance in basis points (default: 50 = 0.5%)
    /// - preferred: (Optional) DEX preferences
    ///   - dex: DEX to use (currently only "UniswapV3")
    ///   - v3_fee: Pool fee tier (500=0.05%, 3000=0.3%, 10000=1%, default: 3000)
    /// 
    /// Returns:
    /// - dex: DEX used for the swap
    /// - router: Router contract address
    /// - amount_out_est: Estimated output amount (before slippage)
    /// - amount_out_min: Minimum output amount (after slippage protection)
    /// - gas: Estimated gas units
    /// - gas_fee_eth: Estimated gas cost in ETH
    /// - approval_required: Whether token approval is needed
    /// - approval_data: (If needed) Approval transaction details
    /// - tx: Complete transaction preview including calldata
    /// 
    /// Examples:
    /// 1. Simple swap with defaults:
    ///    Input: {"from_token": "WETH", "to_token": "USDC", "amount_in": "1"}
    ///    Output: Swap 1 WETH → ~2500 USDC
    /// 
    /// 2. Swap with custom slippage and fee tier:
    ///    Input: {
    ///      "from_token": "0x...",
    ///      "to_token": "0x...",
    ///      "amount_in": "100",
    ///      "slippage_bps": 100,
    ///      "preferred": {"v3_fee": 500}
    ///    }
    /// 
    /// Safety Notes:
    /// - This tool ONLY simulates the swap - no actual transaction is sent
    /// - Check approval_required flag before executing any real transactions
    /// - Review gas estimates and slippage protection before proceeding
    /// - Ensure sufficient balance and allowance for the source token
    #[tool(description = "Simulate token swap on Uniswap V3 with detailed gas estimation and slippage protection. Returns complete transaction preview WITHOUT executing on-chain. Use for safe swap analysis before real transactions.")]
    async fn swap_tokens(
        &self,
        Parameters(input): Parameters<SwapInput>,
    ) -> Result<CallToolResult, McpError> {
        match tools::swap::swap_tokens(&self.cfg, input).await {
            Ok(output) => {
                let json_str = serde_json::to_string_pretty(&output)
                    .unwrap_or_else(|_| "{}".to_string());
                Ok(CallToolResult::success(vec![Content::text(json_str)]))
            }
            Err(e) => {
                let error_msg = match e {
                    crate::types::ToolError::BadRequest(msg) => {
                        format!("Invalid swap parameters: {}. Check token addresses, amount format, and slippage settings.", msg)
                    }
                    crate::types::ToolError::Rpc(msg) => {
                        format!("Swap simulation failed: {}. This could mean insufficient liquidity, unsupported token pair, or insufficient balance.", msg)
                    }
                    crate::types::ToolError::Internal(msg) => {
                        format!("Internal error: {}", msg)
                    }
                };
                Ok(CallToolResult::error(vec![Content::text(error_msg)]))
            }
        }
    }
}

// Prompt Router - for future prompt-based interactions
#[prompt_router]
impl EthServer {
    // Prompts can be added here in the future
}

// ServerHandler implementation with tool_handler and prompt_handler macros
#[tool_handler]
#[prompt_handler]
impl ServerHandler for EthServer {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            protocol_version: ProtocolVersion::V_2024_11_05,
            capabilities: ServerCapabilities::builder()
                .enable_tools()
                .build(),
            server_info: Implementation {
                name: "eth-mcp-server".to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
                ..Default::default()
            },
            instructions: Some(
                "Ethereum MCP Server - Your Gateway to On-Chain Data\n\
                \n\
                This server provides three powerful tools for interacting with Ethereum:\n\
                \n\
                1. get_balance - Query ETH and ERC20 token balances\n\
                   • Supports both native ETH and any ERC20 token\n\
                   • Returns formatted balances with proper decimals\n\
                   • Example: {\"address\": \"0x...\", \"token\": \"0x...\"}\n\
                \n\
                2. get_token_price - Get real-time token prices\n\
                   • Fetches prices from Uniswap V3 pools\n\
                   • Supports USD or ETH denomination\n\
                   • Uses Chainlink oracles for accurate USD prices\n\
                   • Example: {\"token\": \"WETH\", \"base\": \"USD\"}\n\
                \n\
                3. swap_tokens - Simulate token swaps safely\n\
                   • **SIMULATION ONLY - No actual swaps executed**\n\
                   • Estimates output amounts with slippage protection\n\
                   • Calculates gas costs and approval requirements\n\
                   • Example: {\"from_token\": \"WETH\", \"to_token\": \"USDC\", \"amount_in\": \"1\"}\n\
                \n\
                Data Sources:\n\
                • Uniswap V3 QuoterV2 for accurate swap quotes\n\
                • Chainlink oracles for ETH/USD pricing\n\
                • Direct on-chain calls for real-time data\n\
                \n\
                All operations use real blockchain data. Swap simulations are safe and do not execute transactions."
                    .to_string(),
            ),
        }
    }

    async fn initialize(
        &self,
        _request: InitializeRequestParam,
        context: RequestContext<RoleServer>,
    ) -> Result<InitializeResult, McpError> {
        if let Some(http_request_part) = context.extensions.get::<axum::http::request::Parts>() {
            let initialize_headers = &http_request_part.headers;
            let initialize_uri = &http_request_part.uri;
            tracing::info!(?initialize_headers, %initialize_uri, "Initialize from HTTP server");
        }
        Ok(self.get_info())
    }
}

