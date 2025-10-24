use alloy::sol;

sol! {
    #[sol(rpc)]
    interface IERC20 {
        function decimals() external view returns (uint8);
        function symbol() external view returns (string);
        function balanceOf(address) external view returns (uint256);
        function allowance(address owner, address spender) external view returns (uint256);
        function approve(address spender, uint256 amount) external returns (bool);
    }
}


#[cfg(test)]
mod tests {
    #[test]
    fn test_decimals() {
        // let erc20 = IERC20::new(ZERO_ADDR, &provider);
        // let decimals = erc20.decimals().call().await.unwrap();
        // assert_eq!(decimals, 18);
    }
}