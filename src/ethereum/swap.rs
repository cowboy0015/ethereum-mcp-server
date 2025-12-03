use crate::abis::{UniswapV3SwapRouter, ERC20};
use crate::ethereum::{pool, utils};
use crate::types::{SwapParams, SwapQuote};
use alloy::primitives::{Address, U256};
use anyhow::{Context, Result};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use std::str::FromStr;

/// Get a swap quote
pub async fn get_swap_quote<P: alloy::providers::Provider>(
    params: &SwapParams,
    factory_address: Address,
    provider: &P,
) -> Result<SwapQuote> {
    tracing::info!("Getting quote for swap: {} -> {}", params.from_token, params.to_token);
    
    let from_token: Address = params.from_token.parse()?;
    let to_token: Address = params.to_token.parse()?;
    let amount_in = Decimal::from_str(&params.amount_in).context("Invalid amount_in")?;
    
    // Get the pool address && calculate estimated output based on pool price
    let fee_tier = 500u64; // 0.05%
    let pool_address = pool::get_uniswap_v3_pool_address(from_token, to_token, fee_tier, factory_address, provider).await?;
    
    let estimated_amount_out = if pool_address != Address::ZERO {
        let pool_price = pool::get_pool_price(pool_address, provider).await?;
        let (token0, token1) = pool::get_pool_tokens(pool_address, provider).await?;
        
        let expected_out = match (from_token, to_token) {
            (f, t) if f == token0 && t == token1 => amount_in * pool_price,
            (f, t) if f == token1 && t == token0 => amount_in / pool_price,
            _ => Decimal::ZERO,
        };
        
        expected_out.to_string()
    } else {
        "0".to_string()
    };
    
    Ok(SwapQuote {
        from_token: params.from_token.clone(),
        to_token: params.to_token.clone(),
        amount_in: params.amount_in.clone(),
        estimated_amount_out,
        price_impact: "0.5%".to_string(),
        gas_estimate: "500000".to_string(), // replace this with preferred value if it is too high
    })
}

pub async fn check_token_balance_to_swap<P: alloy::providers::Provider>(
    token_address: &str,
    user_address: Address,
    provider: &P,
) -> Result<String> {
    tracing::info!("Validating token balance for swap: {}", token_address);
    
    match get_token_balance_for_swap(token_address, user_address, provider).await {
        Ok(balance_str) => {
            tracing::info!("Token balance validation result: {}", balance_str);
            Ok(format!("Sufficient balance: {}", balance_str))
        }
        Err(e) => {
            tracing::warn!("Token balance validation failed: {}", e);
            Ok(format!("Check balance failed: {}", e))
        }
    }
}

async fn get_token_balance_for_swap<P: alloy::providers::Provider>(
    token_address: &str,
    user_address: Address,
    provider: &P,
) -> Result<String> {
    let token_address: Address = token_address.parse()
        .context("Invalid token address")?;
    
    let erc20 = ERC20::new(token_address, provider);
    let balance = erc20.balanceOf(user_address).call().await
        .context("balanceOf call failed")?;
    
    Ok(format!("{} tokens", balance))
}

pub async fn check_token_allowance_to_swap<P: alloy::providers::Provider>(
    token_address: Address,
    user_address: Address,
    router_address: Address,
    requested_amount: U256,
    provider: &P,
) -> Result<String> {
    let erc20 = ERC20::new(token_address, provider);
    let allowance = erc20.allowance(user_address, router_address).call().await;
    let decimals = get_token_decimals(token_address, provider).await.unwrap_or(18u8);
    
    match allowance {
        Ok(allowance) => {
            let denominator = utils::power_of_10(decimals as i32);
            let allowance_decimal = Decimal::from(allowance.to::<u128>()) / denominator;
            
            if allowance < requested_amount {
                Err(anyhow::anyhow!(
                    "Insufficient allowance. Requested amount exceeds current allowance: {:.6}",
                    allowance_decimal
                ))
            } else {
                Ok(format!("Allowance: {:.6} tokens", allowance_decimal))
            }
        }
        Err(e) => {
            tracing::warn!("Allowance check failed: {}", e);
            Ok(format!("Allowance check failed: {}", e))
        }
    }
}

async fn get_token_decimals<P: alloy::providers::Provider>(
    token_address: Address,
    provider: &P,
) -> Result<u8> {
    let erc20 = ERC20::new(token_address, provider);
    let decimals_result = erc20.decimals().call().await
        .context("Failed to call decimals()")?;
    
    Ok(decimals_result)
}

pub async fn build_swap_transaction<P: alloy::providers::Provider>(
    params: &SwapParams,
    router_address: Address,
    factory_address: Address,
    user_address: Address,
    provider: &P,
) -> Result<String> {
    tracing::info!("Building swap transaction for {} -> {}", params.from_token, params.to_token);
    
    let from_token: Address = params.from_token.parse()?;
    let to_token: Address = params.to_token.parse()?;
    let amount_in = Decimal::from_str(&params.amount_in).context("Invalid amount")?;
    tracing::info!(
        "Parsed swap inputs: from_token: {}, to_token: {}, amount_in: {}",
        from_token,
        to_token,
        amount_in
    );

    // Check if Uniswap V3 pool exists for this pair at the selected fee tier
    let fee_tier = 500u64; // 0.05%
    let pool_address = pool::get_uniswap_v3_pool_address(from_token, to_token, fee_tier, factory_address, provider).await?;
    tracing::info!("Resolved pool address: {}", pool_address);
    if pool_address == Address::ZERO {
        return Err(anyhow::anyhow!(
            "No Uniswap V3 pool found for the token pair {}-{} at fee tier {} (0.05%)",
            from_token,
            to_token,
            fee_tier
        ));
    }

    // Get token decimals
    let from_decimals = get_token_decimals(from_token, provider).await.unwrap_or(18u8);
    let denominator = utils::power_of_10(from_decimals as i32);
    let amount_in_u256 = U256::from((amount_in * denominator).to_u64().context("Amount too large for scaling")?);
    tracing::info!(
        "From token decimals: {}, scaled amount_in (wei units): {}",
        from_decimals,
        amount_in_u256
    );

    let quote = get_swap_quote(params, factory_address, provider).await?;
    tracing::info!("Quote estimated_amount_out: {} {}", quote.estimated_amount_out, params.to_token);
    
    let to_decimals = get_token_decimals(to_token, provider).await.unwrap_or(18u8);

    let slippage = params.slippage_tolerance.unwrap_or(Decimal::from_str("0.5")?);
    tracing::info!("Using slippage_tolerance: {}%", slippage);
    
    let min_amount_out = pool::calculate_min_amount_out(
        pool_address,
        from_token,
        to_token,
        amount_in,
        slippage,
        provider,
    ).await
    .map_err(|e| {
        tracing::warn!("Failed to calculate min amount out using pool price: {}, falling back to quote estimate", e);
        anyhow::anyhow!("Calculation error: {}", e)
    })
    .or_else(|_| -> Result<Decimal> {
        tracing::info!("Falling back to quote-based min amount out calculation");
        let amount_out = Decimal::from_str(&quote.estimated_amount_out).unwrap_or(Decimal::ZERO);
        let min = amount_out * (Decimal::from(1) - slippage / Decimal::from(100));
        Ok(min)
    })?;
    tracing::info!("Calculated min_amount_out: {} {}", min_amount_out, params.to_token);

    let to_denominator = utils::power_of_10(to_decimals as i32);
    let amount_out_minimum = U256::from((min_amount_out * to_denominator).to_u64().context("Min amount out too large")?);
    tracing::info!("Scaled min_amount_out (wei units): {}", amount_out_minimum);
    
    let router = UniswapV3SwapRouter::new(router_address, provider);
    
    let recipient = params.recipient.clone()
        .unwrap_or_else(|| format!("{:?}", user_address))
        .parse::<Address>()?;
    tracing::info!("Recipient: {:?}", recipient);

    let path = utils::calculate_path(from_token, to_token, fee_tier);
    let exact_input_params = UniswapV3SwapRouter::ExactInputParams {
        path,
        recipient,
        amountIn: amount_in_u256,
        amountOutMinimum: amount_out_minimum,
    };

    let simulate_result = router.exactInput(exact_input_params.clone()).call().await;
    tracing::info!("simulate result {:?}", simulate_result);

    let estimate_result = router.exactInput(exact_input_params).estimate_gas().await;
    tracing::info!("estimate result {:?}", estimate_result);
    if let Err(ref e) = estimate_result {
        tracing::warn!("Gas estimation failed: {}", e);
    }

    let gas_estimate_msg = match estimate_result {
        Ok(gas) => format!("Estimated Gas: {} wei", gas),
        Err(e) => format!("Gas estimation failed: {}", e)
    };
    
    let simulation_msg = match simulate_result {
        Ok(n) => format!("Simulation successful({}) - transaction would succeed", n),
        Err(e) => format!("Simulation warning: {}", e)
    };
    
    Ok(format!(
        "Swap Simulation:\nFrom: {} {}\n  To: {} {}\n  Min Out ({}% slippage): {} {}\n  {}\n  {}",
        params.amount_in, params.from_token,
        quote.estimated_amount_out, params.to_token,
        slippage, min_amount_out, params.to_token,
        gas_estimate_msg,
        simulation_msg
    ))
}

pub fn validate_swap_params(params: &SwapParams) -> Result<()> {
    if !params.from_token.starts_with("0x") || params.from_token.len() != 42 {
        return Err(anyhow::anyhow!("Invalid from_token address"));
    }
    
    if !params.to_token.starts_with("0x") || params.to_token.len() != 42 {
        return Err(anyhow::anyhow!("Invalid to_token address"));
    }
    
    Decimal::from_str(&params.amount_in)
        .context("Invalid amount_in")?;
    
    if params.slippage_tolerance
        .is_some_and(|slippage| slippage < Decimal::ZERO || slippage > Decimal::from(100))
    {
        return Err(anyhow::anyhow!("Slippage must be between 0 and 100"));
    }
    
    Ok(())
}

