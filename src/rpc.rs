use alloy::providers::{Provider, ProviderBuilder};
use alloy::primitives::{U256, Address, FixedBytes};
use alloy::signers::local::PrivateKeySigner;
use alloy::network::EthereumWallet;
use crate::config::AppConfig;
use crate::types::ToolError;

pub const ZERO_ADDR: Address = Address::ZERO;

#[allow(deprecated)]
pub async fn build_provider(cfg: &AppConfig) -> anyhow::Result<impl Provider + Clone> {
    let provider = ProviderBuilder::new().on_http(cfg.rpc_url.parse()?);
    Ok(provider)
}

/// 构建带有 wallet 的 provider,用于签名和发送交易
pub async fn build_provider_with_wallet(cfg: &AppConfig) -> anyhow::Result<impl Provider + Clone> {
    let key = cfg.private_key.trim_start_matches("0x");
    let bytes = alloy::hex::decode(key)?;
    if bytes.len() != 32 {
        return Err(anyhow::anyhow!("private key must be 32 bytes"));
    }
    let mut arr = [0u8; 32];
    arr.copy_from_slice(&bytes);
    let signer = PrivateKeySigner::from_bytes(&FixedBytes(arr))?;
    let wallet = EthereumWallet::from(signer);
    
    let provider = ProviderBuilder::new()
        .wallet(wallet)
        .connect_http(cfg.rpc_url.parse()?);
    Ok(provider)
}

pub fn addr_from_privkey(hex_key: &str) -> Result<Address, ToolError> {
    let key = hex_key.trim_start_matches("0x");
    let bytes = alloy::hex::decode(key).map_err(|e| ToolError::BadRequest(e.to_string()))?;
    if bytes.len() != 32 {
        return Err(ToolError::BadRequest("private key must be 32 bytes".into()));
    }
    let mut arr = [0u8; 32];
    arr.copy_from_slice(&bytes);
    let sk = PrivateKeySigner::from_bytes(&FixedBytes(arr)).map_err(|e| ToolError::BadRequest(e.to_string()))?;
    Ok(sk.address())
}

pub fn u256_to_decimal_string(u: U256, decimals: u8) -> String {
    if decimals == 0 { return u.to_string(); }
    let base = U256::from(10u64).pow(U256::from(decimals as u64));
    let intp = u / base; let frac = u % base;
    let mut frac_str = frac.to_string();
    if frac_str.len() < decimals as usize {
        let pad = "0".repeat(decimals as usize - frac_str.len());
        frac_str = format!("{pad}{frac_str}");
    }
    while frac_str.ends_with('0') && !frac_str.is_empty() { frac_str.pop(); }
    if frac_str.is_empty() { intp.to_string() } else { format!("{}.{frac_str}", intp) }
}

pub fn dec_to_u256_scaled(s: &str, decimals: u8) -> Result<U256, String> {
    use std::str::FromStr;
    let s = s.trim();
    let base = U256::from(10u64).pow(U256::from(decimals as u64));
    if !s.contains('.') {
        let int = U256::from_str(s).map_err(|e| e.to_string())?;
        return Ok(int * base);
    }
    let parts: Vec<&str> = s.split('.').collect();
    if parts.len() != 2 { return Err("invalid decimal".into()); }
    let int = if parts[0].is_empty() { U256::ZERO } else { U256::from_str(parts[0]).map_err(|e| e.to_string())? };
    let mut frac = parts[1].to_string();
    if frac.len() > decimals as usize { frac.truncate(decimals as usize); }
    while frac.len() < decimals as usize { frac.push('0'); }
    let frac_u = if frac.is_empty() { U256::ZERO } else { U256::from_str(&frac).map_err(|e| e.to_string())? };
    Ok(int * base + frac_u)
}

pub fn u256_to_hex(u: U256) -> String { format!("0x{:x}", u) }
