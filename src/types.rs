use serde::{Deserialize, Serialize};
use schemars::JsonSchema;
use thiserror::Error;


#[derive(Debug, Error)]
pub enum ToolError {
    #[error("bad_request: {0}")]
    BadRequest(String),
    #[error("rpc_error: {0}")]
    Rpc(String),
    #[error("internal: {0}")]
    Internal(String),
}
pub type ToolResult<T> = Result<T, ToolError>;

/// Input parameters for querying token balances
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct BalanceInput {
    /// Ethereum address to query (must start with 0x)
    #[schemars(description = "Ethereum address to query (checksummed or lowercase, must start with 0x)")]
    pub address: String,
    
    /// Optional ERC20 token contract address. If omitted, returns ETH balance
    #[serde(default)]
    #[schemars(description = "ERC20 token contract address (0x...). Leave empty for ETH balance")]
    pub token: Option<String>,
}
/// Balance query result
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct BalanceOutput {
    /// The queried Ethereum address
    #[schemars(description = "The queried Ethereum address")]
    pub address: String,
    
    /// Token symbol (e.g., ETH, USDC, DAI)
    #[schemars(description = "Token symbol (e.g., ETH, USDC, DAI)")]
    pub symbol: String,
    
    /// Number of decimal places for this token
    #[schemars(description = "Token decimal places (e.g., 18 for ETH, 6 for USDC)")]
    pub decimals: u8,
    
    /// Raw balance value in smallest unit (wei for ETH), as hex string
    #[schemars(description = "Raw balance in smallest unit (wei), hex string starting with 0x")]
    pub raw: String,
    
    /// Human-readable balance (formatted with correct decimals)
    #[schemars(description = "Human-readable balance formatted with correct decimals")]
    pub value: String,
}

/// Input parameters for querying token prices
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct PriceInput {
    /// Token to query: symbol (WETH, USDC, etc.) or contract address (0x...)
    #[schemars(description = "Token symbol (WETH, USDC, DAI) or contract address (0x...)")]
    pub token: String,
    
    /// Price denomination: either 'USD' or 'ETH'
    #[schemars(description = "Price denomination currency: 'USD' or 'ETH'")]
    pub base: String,
}

/// Price query result with routing information
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct PriceOutput {
    /// Token price in the specified base currency
    #[schemars(description = "Token price in the specified base currency")]
    pub price: String,
    
    /// The denomination currency (USD or ETH)
    #[schemars(description = "Denomination currency (USD or ETH)")]
    pub base: String,
    
    /// DEX routing information including pool fees and hops
    #[schemars(description = "DEX routing details: {dex, hops: [{token_in, token_out, fee}]}")]
    pub route: serde_json::Value,
    
    /// Price data sources used (e.g., UniswapV3:QuoterV2, Chainlink:ETH/USD)
    #[schemars(description = "Data sources: ['UniswapV3:QuoterV2', 'Chainlink:ETH/USD']")]
    pub sources: Vec<String>,
    
    /// Unix timestamp when the price was fetched
    #[schemars(description = "Unix timestamp of price data")]
    pub timestamp: u64,
}

/// Swap preferences for DEX selection and pool configuration
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct SwapPreferred {
    /// DEX to use for swap (currently only 'UniswapV3' supported)
    #[schemars(description = "DEX preference (currently only 'UniswapV3')")]
    pub dex: Option<String>,
    
    /// Uniswap V3 pool fee tier: 500 (0.05%), 3000 (0.3%), or 10000 (1%)
    #[schemars(description = "Uniswap V3 fee tier: 500 (0.05%), 3000 (0.3%), 10000 (1%)")]
    pub v3_fee: Option<u32>,
}

/// Input parameters for simulating token swaps
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct SwapInput {
    /// Source token: symbol or contract address
    #[schemars(description = "Source token symbol (WETH, USDC) or address (0x...)")]
    pub from_token: String,
    
    /// Destination token: symbol or contract address
    #[schemars(description = "Destination token symbol or address")]
    pub to_token: String,
    
    /// Amount to swap (human-readable, e.g., '1.5' for 1.5 tokens)
    #[schemars(description = "Amount to swap (human-readable with decimals, e.g., '1.5')")]
    pub amount_in: String,
    
    /// Slippage tolerance in basis points (default: 50 = 0.5%)
    #[schemars(description = "Slippage tolerance in basis points (100 = 1%, default: 50)")]
    pub slippage_bps: Option<u16>,
    
    /// Optional DEX and pool preferences
    #[serde(default)]
    #[schemars(description = "Optional: DEX selection and pool fee preferences")]
    pub preferred: Option<SwapPreferred>,
}
/// Token approval transaction details
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ApprovalData {
    /// Token contract requiring approval
    #[schemars(description = "Token contract address requiring approval")]
    pub token: String,
    
    /// Spender contract (usually the DEX router)
    #[schemars(description = "Spender address (DEX router)")]
    pub spender: String,
    
    /// Approval transaction calldata
    #[schemars(description = "Approval transaction calldata (hex)")]
    pub calldata: String,
    
    /// Amount to approve (typically max uint256)
    #[schemars(description = "Amount to approve (typically max uint256)")]
    pub amount: String,
}

/// Transaction preview with execution details
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct TxPreview {
    /// Target contract address
    #[schemars(description = "Target contract address")]
    pub to: String,
    
    /// ETH value to send (usually '0x0' for swaps)
    #[schemars(description = "ETH value to send with transaction (hex)")]
    pub value: String,
    
    /// Transaction calldata
    #[schemars(description = "Transaction calldata (hex)")]
    pub data: String,
    
    /// Sender address
    #[schemars(description = "Transaction sender address")]
    pub from: String,
    
    /// Simulation method used
    #[schemars(description = "Simulation method: 'eth_call + eth_estimateGas'")]
    pub simulation: String,
}

/// Swap simulation result with detailed breakdown
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct SwapOutput {
    /// DEX used for the swap
    #[schemars(description = "DEX protocol name (e.g., 'UniswapV3')")]
    pub dex: String,
    
    /// Router contract address
    #[schemars(description = "DEX router contract address")]
    pub router: String,
    
    /// Estimated output amount (before slippage)
    #[schemars(description = "Estimated output amount (best case, no slippage)")]
    pub amount_out_est: String,
    
    /// Minimum output amount (with slippage protection)
    #[schemars(description = "Minimum output amount (worst case, with slippage)")]
    pub amount_out_min: String,
    
    /// Estimated gas units
    #[schemars(description = "Estimated gas units required")]
    pub gas: u64,
    
    /// Estimated gas cost in ETH
    #[schemars(description = "Estimated gas cost in ETH")]
    pub gas_fee_eth: String,
    
    /// Whether token approval is required
    #[schemars(description = "Whether approval transaction is needed before swap")]
    pub approval_required: bool,
    
    /// Approval transaction details (if required)
    #[schemars(description = "Approval transaction details (if approval_required=true)")]
    pub approval_data: Option<ApprovalData>,
    
    /// Complete transaction preview
    #[schemars(description = "Complete swap transaction details")]
    pub tx: TxPreview,
}

pub fn now_ts() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}
