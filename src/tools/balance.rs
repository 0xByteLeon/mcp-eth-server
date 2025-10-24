use crate::{rpc::build_provider, types::{BalanceInput, BalanceOutput, ToolError, ToolResult}};
use alloy::primitives::{Address, U256};
use alloy::providers::Provider;
use crate::uniswap::erc20::IERC20;
use crate::config::AppConfig;

pub async fn get_balance(cfg: &AppConfig, input: BalanceInput) -> ToolResult<BalanceOutput> {
    let provider = build_provider(cfg).await.map_err(|e| ToolError::Rpc(e.to_string()))?;
    let addr: Address = input.address.parse().map_err(|_| ToolError::BadRequest("invalid address".into()))?;

    if let Some(token) = input.token {
        let token_addr: Address = token.parse().map_err(|_| ToolError::BadRequest("invalid token".into()))?;
        
        let erc20 = IERC20::new(token_addr, provider);
        let decimals = erc20.decimals().call().await.map_err(|e| ToolError::Rpc(e.to_string()))?;
        let symbol = erc20.symbol().call().await.unwrap_or_else(|_| "TKN".into());
        let raw: U256 = erc20.balanceOf(addr).call().await.map_err(|e| ToolError::Rpc(e.to_string()))?;
        let value = crate::rpc::u256_to_decimal_string(raw, decimals);
        Ok(BalanceOutput { address: format!("{addr:?}"), symbol, decimals, raw: format!("0x{:x}", raw), value })
    } else {
        let raw: U256 = provider.get_balance(addr).await.map_err(|e| ToolError::Rpc(e.to_string()))?;
        let value = crate::rpc::u256_to_decimal_string(raw, 18);
        Ok(BalanceOutput { address: format!("{addr:?}"), symbol: "ETH".into(), decimals: 18, raw: format!("0x{:x}", raw), value })
    }
}

#[cfg(test)]
mod tests {
    use crate::{config::AppConfig, tools::balance::get_balance, types::BalanceInput};


    #[tokio::test]
    async fn test_get_balance() {

        let cfg = AppConfig::from_yaml("config.testnet.yaml").unwrap();
        println!("cfg: {:?}", cfg);
        let input = BalanceInput{address: "0xfFf9976782d46CC05630D1f6eBAb18b2324d6B14".into(), token: Some(cfg.addr_weth.to_string())};
        let out = get_balance(&cfg, input).await;
        if let Ok(out) = out {
            println!("out: {:?}", out);
            assert_eq!(out.symbol, "WETH");
            assert_eq!(out.decimals, 18);
            // assert_ne!(out.raw, "0x0");
            // assert_eq!(out.value, "0");
        } else {
            panic!("Error: {:?}", out);
        }
    }
}