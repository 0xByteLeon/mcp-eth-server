use crate::{
    config::AppConfig,
    types::{PriceInput, PriceOutput, ToolError, ToolResult, now_ts},
    uniswap::erc20::IERC20,
    uniswap::v3::IQuoterV2,
};
use alloy::primitives::{Address, U256};
use crate::rpc::{build_provider, u256_to_decimal_string, ZERO_ADDR};

fn resolve_token(token: &str, cfg: &AppConfig) -> Result<Address, ToolError> {
    let t = token.to_uppercase();
    
    // Special handling for ETH/WETH
    if t == "ETH" || t == "WETH" { 
        return Ok(cfg.addr_weth.parse().unwrap()); 
    }
    
    // Try to parse as address directly
    if let Ok(a) = token.parse() { 
        return Ok(a); 
    }
    
    // Look up in token_addresses map
    if let Some(addr) = cfg.token_addresses.get(&t) {
        return addr.parse()
            .map_err(|e| ToolError::BadRequest(format!("Invalid address for token {}: {}", t, e)));
    }
    
    // Token symbol not found
    Err(ToolError::BadRequest(
        format!("Unknown token symbol '{}'. Either pass the contract address directly or configure it via TOKEN_{} environment variable", 
                token, t)
    ))
}

async fn token_decimals<P: alloy::providers::Provider + Clone>(provider: &P, addr: Address) -> Result<u8, ToolError> {
    if addr == ZERO_ADDR { return Ok(18); }
    let erc20: IERC20::IERC20Instance<&P> = IERC20::new(addr, provider);
    erc20.decimals().call().await.map_err(|e| {
        tracing::error!("Error getting token decimals for address {}: {}", addr, e);
        ToolError::BadRequest(format!(
            "Invalid ERC20 token address: {}. The address does not contain a valid ERC20 contract. Error: {}", 
            addr, e
        ))
    })
}

/// Query a single Uniswap V3 pool for price using quoteExactInputSingle
/// Returns (amountOut, fee_used) if successful
async fn quote_single_pool<P: alloy::providers::Provider + Clone>(
    quoter: &IQuoterV2::IQuoterV2Instance<&P>,
    token_in: Address,
    token_out: Address,
    amount_in: U256,
    fees: &[u32],
) -> Result<(U256, u32), ToolError> {
    use alloy::primitives::Uint;
    
    for &fee in fees {
        let params = IQuoterV2::QuoteExactInputSingleParams {
            tokenIn: token_in,
            tokenOut: token_out,
            amountIn: amount_in,
            fee: Uint::<24, 1>::from(fee),
            sqrtPriceLimitX96: Uint::<160, 3>::ZERO,
        };
        
        if let Ok(result) = quoter.quoteExactInputSingle(params).call().await {
            let amount_out = result.amountOut;
            if amount_out > U256::ZERO {
                return Ok((amount_out, fee));
            }
        }
    }
    
    Err(ToolError::Rpc(format!(
        "No viable V3 pool found for {token_in:?} -> {token_out:?}"
    )))
}

pub async fn get_token_price(cfg: &AppConfig, input: PriceInput) -> ToolResult<PriceOutput> {
    let base = input.base.to_uppercase();
    if base != "USD" && base != "ETH" { 
        return Err(ToolError::BadRequest("base must be USD or ETH".into())); 
    }

    let provider = build_provider(cfg).await.map_err(|e| ToolError::Rpc(e.to_string()))?;
    let quoter = IQuoterV2::new(cfg.addr_uv3_quoter.parse().unwrap(), &provider);

    let token_addr = resolve_token(&input.token, cfg)?;
    let weth: Address = cfg.addr_weth.parse().unwrap();
    let usdc: Address = cfg.addr_usdc.parse().unwrap();
    
    let fees = [500u32, 3000, 10000];

    // Handle base == "ETH"
    if base == "ETH" {
        // Special case: if token is WETH, price is 1
        if token_addr == weth {
            return Ok(PriceOutput {
                price: "1".into(),
                base,
                route: serde_json::json!({ "dex": "N/A", "hops": [] }),
                sources: vec!["identity".into()],
                timestamp: now_ts(),
            });
        }

        // Query token -> WETH
        let token_dec = token_decimals(&provider, token_addr).await?;
        let one_token = U256::from(10u128).pow(U256::from(token_dec as u64));
        
        let (amount_out_weth, fee) = quote_single_pool(
            &quoter,
            token_addr,
            weth,
            one_token,
            &fees,
        ).await?;

        let price_in_eth = u256_to_decimal_string(amount_out_weth, 18);

        return Ok(PriceOutput {
            price: price_in_eth,
            base,
            route: serde_json::json!({
                "dex": "UniswapV3",
                "hops": [{
                    "token_in": format!("{token_addr:?}"),
                    "token_out": format!("{weth:?}"),
                    "fee": fee
                }]
            }),
            sources: vec!["UniswapV3:QuoterV2".into()],
            timestamp: now_ts(),
        });
    }

    // Handle base == "USD"
    // Special case: if token is USDC, price is 1
    if token_addr == usdc {
        return Ok(PriceOutput {
            price: "1".into(),
            base,
            route: serde_json::json!({ "dex": "N/A", "hops": [] }),
            sources: vec!["identity".into()],
            timestamp: now_ts(),
        });
    }

    let token_dec = token_decimals(&provider, token_addr).await?;
    let one_token = U256::from(10u128).pow(U256::from(token_dec as u64));

    // Try direct token -> USDC route first
    if let Ok((amount_out_usdc, fee)) = quote_single_pool(
        &quoter,
        token_addr,
        usdc,
        one_token,
        &fees,
    ).await {
        let usdc_dec = token_decimals(&provider, usdc).await?;
        let price_in_usd = u256_to_decimal_string(amount_out_usdc, usdc_dec);

        return Ok(PriceOutput {
            price: price_in_usd,
            base,
            route: serde_json::json!({
                "dex": "UniswapV3",
                "hops": [{
                    "token_in": format!("{token_addr:?}"),
                    "token_out": format!("{usdc:?}"),
                    "fee": fee
                }]
            }),
            sources: vec!["UniswapV3:QuoterV2".into()],
            timestamp: now_ts(),
        });
    }

    // Fallback: token -> WETH -> USDC (two hops)
    let (amount_out_weth, fee1) = quote_single_pool(
        &quoter,
        token_addr,
        weth,
        one_token,
        &fees,
    ).await?;

    let (amount_out_usdc, fee2) = quote_single_pool(
        &quoter,
        weth,
        usdc,
        amount_out_weth,
        &fees,
    ).await?;

    let usdc_dec = token_decimals(&provider, usdc).await?;
    let price_in_usd = u256_to_decimal_string(amount_out_usdc, usdc_dec);

    Ok(PriceOutput {
        price: price_in_usd,
        base,
        route: serde_json::json!({
            "dex": "UniswapV3",
            "hops": [
                {
                    "token_in": format!("{token_addr:?}"),
                    "token_out": format!("{weth:?}"),
                    "fee": fee1
                },
                {
                    "token_in": format!("{weth:?}"),
                    "token_out": format!("{usdc:?}"),
                    "fee": fee2
                }
            ]
        }),
        sources: vec!["UniswapV3:QuoterV2".into()],
        timestamp: now_ts(),
    })
}


#[cfg(test)]
mod tests {
    use crate::{config::AppConfig, tools::price::get_token_price, types::{now_ts, PriceInput}};

    #[tokio::test]
    async fn test_get_token_price() {
        let cfg = AppConfig::from_yaml("config.testnet.yaml").unwrap();
        
        // Test WETH -> USD (should use WETH->USDC route)
        let input = PriceInput{token: "WETH".into(), base: "USD".into()};
        let out = get_token_price(&cfg, input).await;
        if let Ok(out) = out {
            println!("WETH/USD: {:?}", out);
            assert_ne!(out.price, "0");
            assert_eq!(out.base, "USD");
            assert_eq!(out.sources, vec!["UniswapV3:QuoterV2".to_string()]);
            assert_eq!(out.timestamp, now_ts());
        } else {
            panic!("Error: {:?}", out);
        }
        
        // Test WETH -> ETH (should be identity: price = 1)
        let input = PriceInput{token: "WETH".into(), base: "ETH".into()};
        let out = get_token_price(&cfg, input).await;
        if let Ok(out) = out {
            println!("WETH/ETH: {:?}", out);
            assert_eq!(out.price, "1");
            assert_eq!(out.base, "ETH");
            assert_eq!(out.sources, vec!["identity".to_string()]);
            assert_eq!(out.timestamp, now_ts());
        } else {
            panic!("Error: {:?}", out);
        }
        
        // Test USDC -> USD (should be identity: price = 1)
        let input = PriceInput{token: "USDC".into(), base: "USD".into()};
        let out = get_token_price(&cfg, input).await;
        if let Ok(out) = out {
            println!("USDC/USD: {:?}", out);
            assert_eq!(out.price, "1");
            assert_eq!(out.base, "USD");
            assert_eq!(out.sources, vec!["identity".to_string()]);
            assert_eq!(out.timestamp, now_ts());
        } else {
            panic!("Error: {:?}", out);
        }
        
        // Test UNI -> USD (may use direct pool or fallback to UNI->WETH->USDC)
        let input = PriceInput{token: "0x1f9840a85d5aF5bf1D1762F925BDADdC4201F984".into(), base: "USD".into()};
        let out = get_token_price(&cfg, input).await;
        if let Ok(out) = out {
            println!("UNI/USD: {:?}", out);
            assert_ne!(out.price, "0");
            assert_eq!(out.base, "USD");
            assert_eq!(out.sources, vec!["UniswapV3:QuoterV2".to_string()]);
            assert_eq!(out.timestamp, now_ts());
        } else {
            println!("Note: UNI/USD test may fail on testnet due to low liquidity");
        }

        // Test UNI -> ETH
        let input = PriceInput{token: "0x1f9840a85d5aF5bf1D1762F925BDADdC4201F984".into(), base: "ETH".into()};
        let out = get_token_price(&cfg, input).await;
        if let Ok(out) = out {
            println!("UNI/ETH: {:?}", out);
            assert_ne!(out.price, "0");
            assert_eq!(out.base, "ETH");
            assert_eq!(out.sources, vec!["UniswapV3:QuoterV2".to_string()]);
            assert_eq!(out.timestamp, now_ts());
        } else {
            println!("Note: UNI/ETH test may fail on testnet due to low liquidity");
        }
    }
}