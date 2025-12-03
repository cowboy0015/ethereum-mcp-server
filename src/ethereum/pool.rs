// Uniswap V3 pool operations

use crate::abis::{UniswapV3Factory, UniswapV3Pool, ERC20};
use crate::ethereum::utils;
use alloy::primitives::{Address, Uint};
use anyhow::{Context, Result};
use rust_decimal::Decimal;

/// Get the Uniswap V3 pool address for a token pair and fee tier
pub async fn get_uniswap_v3_pool_address<P: alloy::providers::Provider>(
    token_a: Address,
    token_b: Address,
    fee: u64,
    factory_address: Address,
    provider: &P,
) -> Result<Address> {
    let factory = UniswapV3Factory::new(factory_address, provider);

    let fee = Uint::from(fee);

    let pool = factory.getPool(token_a, token_b, fee).call().await
        .context("getPool call failed")?;

    if pool != Address::ZERO {
        return Ok(pool);
    }

    // Check if reverse ordered pool exist
    let pool_reversed = factory.getPool(token_b, token_a, fee).call().await
        .context("getPool (reversed) call failed")?;

    Ok(pool_reversed)
}

/// Get token0 and token1 addresses 
pub async fn get_pool_tokens<P: alloy::providers::Provider>(
    pool_address: Address,
    provider: &P,
) -> Result<(Address, Address)> {
    tracing::info!("Getting tokens from pool: {:?}", pool_address);
    let pool = UniswapV3Pool::new(pool_address, provider);
    
    // Get token addresses
    let token0 = pool.token0().call().await
        .context("Failed to call token0() on pool")?;
    let token1 = pool.token1().call().await
        .context("Failed to call token1() on pool")?;
    
    Ok((token0, token1))
}

/// Get current price
pub async fn get_pool_price<P: alloy::providers::Provider>(
    pool_address: Address,
    provider: &P,
) -> Result<Decimal> {
    tracing::info!("Getting price from pool: {:?}", pool_address);

    let pool = UniswapV3Pool::new(pool_address, provider);
    
    let slot0 = pool.slot0().call().await.context("Failed to call slot0() on pool")?;
    let token0 = pool.token0().call().await.context("Failed to call token0() on pool")?;
    let token1 = pool.token1().call().await.context("Failed to call token1() on pool")?;

    let sqrt_price = slot0.sqrtPriceX96;
    
    
    let token0_decimals = get_token_decimals(token0, provider).await.unwrap_or(18u8);
    let token1_decimals = get_token_decimals(token1, provider).await.unwrap_or(18u8);
    
    use alloy::primitives::U256;
    let q96 = U256::from(1u128 << 96);
    let sqrt_price = U256::from(sqrt_price);
    
    let scale = U256::from(10u128.pow(18));
    
    let ratio = (sqrt_price * scale) / q96;
    let ratio = Decimal::from(ratio.to::<u128>()) / Decimal::from(10u128.pow(18));
    
    let mut price = ratio * ratio;
    
    let decimal_diff: i32 = (token0_decimals as i32) - (token1_decimals as i32);
    if decimal_diff > 0 {
        price *= utils::power_of_10(decimal_diff);
    } else if decimal_diff < 0 {
        price /= utils::power_of_10(-decimal_diff);
    }

    Ok(price)
}

/// Calculate minimum amount out based on pool price, amount in, and slippage
pub async fn calculate_min_amount_out<P: alloy::providers::Provider>(
    pool_address: Address,
    from_token: Address,
    to_token: Address,
    amount_in: Decimal,
    slippage_percentage: Decimal,
    provider: &P,
) -> Result<Decimal> {
    tracing::info!("Calculating min amount out for swap: {} -> {}, amount_in: {}, slippage: {}%", 
        from_token, to_token, amount_in, slippage_percentage);
    
    // Get pool price and token addresses
    let pool_price = get_pool_price(pool_address, provider).await?;
    let (token0, token1) = get_pool_tokens(pool_address, provider).await?;
    
    let expected_amount_out = match (from_token, to_token) {
        (f, t) if f == token0 && t == token1 => amount_in * pool_price,
        (f, t) if f == token1 && t == token0 => amount_in / pool_price,
        _ => return Err(anyhow::anyhow!(
            "Token mismatch: from_token and to_token don't match pool token pair (token0: {}, token1: {})",
            token0, token1
        )),
    };
    let min_amount_out = expected_amount_out * (Decimal::from(1) - slippage_percentage / Decimal::from(100));
    
    tracing::info!("Calculated min amount out: {} (expected: {}, slippage: {}%)", 
        min_amount_out, expected_amount_out, slippage_percentage);
    
    Ok(min_amount_out)
}

async fn get_token_decimals<P: alloy::providers::Provider>(
    token_address: Address,
    provider: &P,
) -> Result<u8> {
    let erc20 = ERC20::new(token_address, provider);
    let decimals_result = erc20.decimals().call().await
        .context("decimals call failed")?;
    
    Ok(decimals_result)
}

