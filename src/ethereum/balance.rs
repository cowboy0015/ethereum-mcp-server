// Balance-related operations

use crate::abis::ERC20;
use crate::ethereum::utils;
use crate::types::BalanceQuery;
use alloy::primitives::Address;
use anyhow::{Context, Result};

pub async fn get_token_decimals<P: alloy::providers::Provider>(
    token_address: Address,
    provider: &P,
) -> Result<u8> {
    let erc20 = ERC20::new(token_address, provider);
    let decimals_result = erc20.decimals().call().await
        .context("decimals call failed")?;
    
    Ok(decimals_result)
}

pub async fn get_eth_balance<P: alloy::providers::Provider>(
    address: &str,
    provider: &P,
) -> Result<String> {
    let addr: Address = address.parse().context("Invalid address")?;
    let balance = provider.get_balance(addr).await?;
    Ok(format!("ETH balance: {}", utils::wei_to_eth(&balance)))
}

pub async fn get_token_balance<P: alloy::providers::Provider>(
    token_address: &str,
    holder_address: &str,
    provider: &P,
) -> Result<String> {
    let token_addr: Address = token_address.parse()
        .context("Invalid token address")?;
    let holder_addr: Address = holder_address.parse()
        .context("Invalid holder address")?;
    
    let erc20 = ERC20::new(token_addr, provider);
    
    let balance = erc20.balanceOf(holder_addr).call().await
        .context("Failed to call balanceOf")?;
    
    Ok(format!("Token balance: {}", balance))
}

pub async fn get_balance<P: alloy::providers::Provider>(
    params: &BalanceQuery,
    provider: &P,
) -> Result<String> {
    match &params.token_address {
        Some(token) => Ok(format!("ERC20 balance: {}", 
            get_token_balance(token, &params.address, provider).await?)),
        None => get_eth_balance(&params.address, provider).await,
    }
}

