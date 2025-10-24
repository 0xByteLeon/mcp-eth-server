use crate::{
    config::AppConfig,
    rpc::{
        addr_from_privkey, build_provider_with_wallet, dec_to_u256_scaled, u256_to_decimal_string,
    },
    types::{now_ts, SwapInput, SwapOutput, ToolError, ToolResult, TxPreview},
    uniswap::{
        erc20::IERC20,
        v3::{IQuoterV2, ISwapRouter02},
    },
};

use alloy::primitives::aliases::U24;
use alloy::{
    primitives::{hex, Address, U160, U256},
    providers::Provider,
    rpc::types::TransactionRequest,
    sol_types::SolCall,
};

fn resolve_addr(token: &str, cfg: &AppConfig) -> Result<Address, ToolError> {
    let t = token.to_uppercase();
    if t == "ETH" || t == "WETH" {
        return Ok(cfg.addr_weth.parse().unwrap());
    }
    if let Ok(a) = token.parse() {
        return Ok(a);
    }
    if let Some(addr) = cfg.token_addresses.get(&t) {
        return addr
            .parse()
            .map_err(|e| ToolError::BadRequest(format!("Invalid address for token {}: {}", t, e)));
    }
    Err(ToolError::BadRequest(format!(
        "Unknown token symbol '{}'. Configure via token_addresses or pass contract address directly",
        token
    )))
}

async fn token_decimals<P: alloy::providers::Provider + Clone>(
    provider: &P,
    addr: Address,
) -> Result<u8, ToolError> {
    let erc20 = IERC20::new(addr, provider);
    erc20.decimals().call().await.map_err(|e| {
        tracing::error!("Error getting decimals: {}", e);
        ToolError::Rpc(e.to_string())
    })
}

/// 自动 approve + 模拟 swap 流程
pub async fn swap_tokens(cfg: &AppConfig, input: SwapInput) -> ToolResult<SwapOutput> {
    // 1. 基础准备 - 使用带 wallet 的 provider 来自动签名交易
    let provider = build_provider_with_wallet(cfg)
        .await
        .map_err(|e| ToolError::Rpc(e.to_string()))?;
    let from_addr = addr_from_privkey(&cfg.private_key)?;

    let from_token = resolve_addr(&input.from_token, cfg)?;
    let to_token = resolve_addr(&input.to_token, cfg)?;

    // 2. 计算输入量
    let from_dec = token_decimals(&provider, from_token).await?;
    let to_dec = token_decimals(&provider, to_token).await?;
    let amount_in =
        dec_to_u256_scaled(&input.amount_in, from_dec).map_err(|e| ToolError::BadRequest(e))?;
    let fee = input
        .preferred
        .as_ref()
        .and_then(|p| p.v3_fee)
        .unwrap_or(3000);

    let router_addr: Address = cfg.addr_uv3_router.parse().unwrap();
    let erc20 = IERC20::new(from_token, &provider);

    // 3. 报价
    let quoter = IQuoterV2::new(cfg.addr_uv3_quoter.parse().unwrap(), &provider);
    let quote_result = quoter
        .quoteExactInputSingle(IQuoterV2::QuoteExactInputSingleParams {
            tokenIn: from_token,
            tokenOut: to_token,
            fee: U24::from(fee),
            amountIn: amount_in,
            sqrtPriceLimitX96: U160::ZERO,
        })
        .call()
        .await
        .map_err(|e| ToolError::Rpc(format!("quoter failed: {e}")))?;
    let amount_out_est = quote_result.amountOut;
    if amount_out_est.is_zero() {
        return Err(ToolError::Rpc("quote returned zero".into()));
    }

    // 4. 计算滑点
    let bps = input
        .slippage_bps
        .unwrap_or(cfg.default_slippage_bps.unwrap_or(50));
    let amount_out_min =
        amount_out_est.saturating_mul(U256::from(10_000u64 - bps as u64)) / U256::from(10_000u64);

    // 5. 检查余额与授权
    let balance_in = erc20
        .balanceOf(from_addr)
        .call()
        .await
        .map_err(|e| ToolError::Rpc(e.to_string()))?;
    let allowance = erc20
        .allowance(from_addr, router_addr)
        .call()
        .await
        .map_err(|e| ToolError::Rpc(e.to_string()))?;
    // 再次确认余额是否足够
    if balance_in < amount_in {
        return Err(ToolError::Rpc(format!(
            "insufficient token balance: need {}, have {}",
            u256_to_decimal_string(amount_in, from_dec),
            u256_to_decimal_string(balance_in, from_dec)
        )));
    }
    tracing::info!("balance_in: {:?}", balance_in);
    tracing::info!("allowance: {:?}", allowance);
    tracing::info!("amount_in: {:?}", amount_in);
    // 6. 自动 approve
    // if allowance < amount_in {
    //     let max = U256::MAX;
    //     tracing::info!(
    //         "Auto-approving router {:?} for token {:?}",
    //         router_addr,
    //         from_token
    //     );

    //     let approve_tx = erc20.approve(router_addr, max);

    //     // 使用 signer 直接签名并广播交易
    //     let pending = approve_tx
    //         .send()
    //         .await
    //         .map_err(|e| ToolError::Rpc(format!("approve send failed: {e}")))?;

    //     tracing::info!("Sent approve tx: {:?}", pending.tx_hash());

    //     // 等待确认（可选）
    //     let _receipt = pending
    //         .watch()
    //         .await
    //         .map_err(|e| ToolError::Rpc(format!("approve confirm failed: {e}")))?;
    // }

    // 7. 构造 swap calldata
    let data = ISwapRouter02::exactInputSingleCall {
        params: ISwapRouter02::ExactInputSingleParams {
            tokenIn: from_token,
            tokenOut: to_token,
            fee: U24::from(fee),
            recipient: from_addr,
            deadline: U256::from((now_ts() + 600) as u64),
            amountIn: amount_in,
            amountOutMinimum: amount_out_min,
            sqrtPriceLimitX96: U160::ZERO,
        },
    }
    .abi_encode();

    let tx = TransactionRequest {
        from: Some(from_addr),
        to: Some(router_addr.into()),
        input: data.clone().into(),
        value: Some(U256::ZERO),
        ..Default::default()
    };

    // 8. 模拟 swap (eth_call + estimateGas)
    let gas_est = provider
        .estimate_gas(tx.clone())
        .await
        .unwrap_or(250_000u64);
    let gas_price = provider.get_gas_price().await.unwrap_or(20_000_000_000u128);
    let gas_fee_eth = u256_to_decimal_string(U256::from(gas_est) * U256::from(gas_price), 18);

    Ok(SwapOutput {
        dex: "UniswapV3".into(),
        router: format!("{router_addr:?}"),
        amount_out_est: u256_to_decimal_string(amount_out_est, to_dec),
        amount_out_min: u256_to_decimal_string(amount_out_min, to_dec),
        gas: gas_est,
        gas_fee_eth,
        approval_required: false,
        approval_data: None,
        tx: TxPreview {
            to: format!("{router_addr:?}"),
            value: "0x0".into(),
            data: format!("0x{}", hex::encode(data)),
            from: format!("{from_addr:?}"),
            simulation: "eth_call + auto-approve + eth_estimateGas".into(),
        },
    })
}

#[cfg(test)]
mod tests {
    use alloy::{signers::local::PrivateKeySigner};

    use crate::{
        config::AppConfig,
        tools::swap::swap_tokens,
        types::{SwapInput, SwapPreferred},
    };

    #[tokio::test]
    async fn test_swap_tokens() {
        let cfg = AppConfig::from_yaml("config.testnet.yaml").unwrap();
        let input = SwapInput {
            from_token: "WETH".into(),
            to_token: "UNI".into(),
            amount_in: "0.01".into(),
            slippage_bps: None,
            preferred: Some(SwapPreferred {
                dex: Some("UniswapV3".into()),
                v3_fee: Some(3000),
            }),
        };

        let out = swap_tokens(&cfg, input).await.unwrap();
        println!("swap preview: {:#?}", out);
    }

    #[tokio::test]
    async fn gen_wallet() {
        // generate a new private key
        let signer = PrivateKeySigner::random();
        println!("private key: {:?}", signer.to_bytes());
        println!("address: {:?}", signer.address());
    }
}
