use alloy::sol;

sol! {
    #[sol(rpc)]
    interface IQuoterV2 {
        function quoteExactInput(bytes memory path, uint256 amountIn) external
        returns (
            uint256 amountOut,
            uint160[] memory sqrtPriceX96AfterList,
            uint32[] memory initializedTicksCrossedList,
            uint256 gasEstimate
        );
        struct QuoteExactInputSingleParams {
            address tokenIn;
            address tokenOut;
            uint256 amountIn;
            uint24 fee;
            uint160 sqrtPriceLimitX96;
        }
    
        /// @notice Returns the amount out received for a given exact input but for a swap of a single pool
        /// @param params The params for the quote, encoded as `QuoteExactInputSingleParams`
        /// tokenIn The token being swapped in
        /// tokenOut The token being swapped out
        /// fee The fee of the token pool to consider for the pair
        /// amountIn The desired input amount
        /// sqrtPriceLimitX96 The price limit of the pool that cannot be exceeded by the swap
        /// @return amountOut The amount of `tokenOut` that would be received
        /// @return sqrtPriceX96After The sqrt price of the pool after the swap
        /// @return initializedTicksCrossed The number of initialized ticks that the swap crossed
        /// @return gasEstimate The estimate of the gas that the swap consumes
        function quoteExactInputSingle(QuoteExactInputSingleParams memory params)
            external
            returns (
                uint256 amountOut,
                uint160 sqrtPriceX96After,
                uint32 initializedTicksCrossed,
                uint256 gasEstimate
            );
    }
    #[sol(rpc)]
    interface ISwapRouter02 {
        struct ExactInputSingleParams {
            address tokenIn;
            address tokenOut;
            uint24 fee;
            address recipient;
            uint256 deadline;
            uint256 amountIn;
            uint256 amountOutMinimum;
            uint160 sqrtPriceLimitX96;
        }
        function exactInputSingle(ExactInputSingleParams calldata params) external payable returns (uint256 amountOut);
    }
    
}

pub fn encode_v3_path_single(token_in: [u8; 20], fee: u32, token_out: [u8; 20]) -> Vec<u8> {
    let mut v = Vec::with_capacity(43);
    v.extend_from_slice(&token_in);
    let fb = fee.to_be_bytes();
    v.extend_from_slice(&fb[1..4]);
    v.extend_from_slice(&token_out);
    v
}


