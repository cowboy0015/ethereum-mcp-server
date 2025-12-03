// Token price fetching operations

use anyhow::{Context, Result};

/// Get token price from CoinGecko
pub async fn get_token_price(token: &str, currency: Option<&str>) -> Result<String> {
    let currency = currency.unwrap_or("usd").to_lowercase();
    let base_url = "https://api.coingecko.com/api/v3";
    let demo_api_key = "CG-9YzEhoX1cjXSwdH844zpG4RW";
    
    if token.to_lowercase() == "eth" || token.to_lowercase() == "ethereum" {
        // Get ether price
        let url = format!("{}/simple/price?ids=ethereum&vs_currencies={}&x_cg_demo_api_key={}", base_url, currency, demo_api_key);
        let response = reqwest::get(&url).await
            .context("Failed to fetch price")?;
        
        let json: serde_json::Value = response.json().await
            .context("Failed to parse response")?;
        
        let price = json["ethereum"][&currency].as_f64()
            .ok_or_else(|| anyhow::anyhow!("Price not found"))?;
        
        return Ok(format!("ETH: {:.2} {}", price, currency.to_uppercase()));
    }
    
    if token.starts_with("0x") {
        // Get price by contract address
        let url = format!("{}/simple/token_price/ethereum?contract_addresses={}&vs_currencies={}&x_cg_demo_api_key={}", 
            base_url, token, currency, demo_api_key);
        let response = reqwest::get(&url).await
            .context("Failed to fetch price")?;
        
        let json: serde_json::Value = response.json().await
            .context("Failed to parse response")?;
        
        if let Some(price_obj) = json.as_object().and_then(|obj| {
            obj.get(&token.to_lowercase())
        }) {
            if let Some(price) = price_obj[&currency].as_f64() {
                return Ok(format!("Token {}: {:.2} {}", token, price, currency.to_uppercase()));
            }
        }
        
        return Err(anyhow::anyhow!("Price not found for contract: {}", token));
    }
    
    let symbol = token.to_lowercase();
    let token_ids = match symbol.as_str() {
        "usdc" => "usd-coin",
        "usdt" => "tether",
        "dai" => "dai",
        "weth" => "weth",
        "link" => "chainlink",
        _ => return Err(anyhow::anyhow!("Unrecognized token symbol: {}. Please use contract address", token)),
    };
    // Get price by symbol
    let url = format!("{}/simple/price?ids={}&vs_currencies={}&x_cg_demo_api_key={}", base_url, token_ids, currency, demo_api_key);
    let response = reqwest::get(&url).await
        .context("Failed to fetch price")?;
    
    let json: serde_json::Value = response.json().await
        .context("Failed to parse response")?;
    
    let price = json[token_ids][&currency].as_f64()
        .ok_or_else(|| anyhow::anyhow!("Price not found"))?;
    
    Ok(format!("{}: {:.2} {}", token.to_uppercase(), price, currency.to_uppercase()))
}

