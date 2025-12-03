mod balance;
mod price;
mod pool;
mod swap;
mod utils;

pub use balance::*;
pub use price::*;
pub use pool::*;
pub use swap::*;
pub use utils::*;

use crate::types::{BalanceQuery, SwapParams, SwapQuote};
use alloy::primitives::Address;
use alloy::providers::Provider;
use alloy::providers::ProviderBuilder;
use alloy::signers::local::PrivateKeySigner;
use anyhow::{Context, Result};
use rust_decimal::Decimal;
use std::str::FromStr;
use crate::config::Config;

pub struct EthereumService {
    rpc_url: String,
    uniswap_v3_router: Address,
    uniswap_v3_factory: Address,
    signer: PrivateKeySigner,
}

impl EthereumService {
    pub async fn init(config: Config) -> Result<Self> {
        let Config {rpc_url, uniswap_v3_router, uniswap_v3_factory, private_key, ..} = config;
        let signer = Self::generate_signer_from_pk(private_key)?;
        Ok(Self {
            rpc_url,
            uniswap_v3_router: Address::from_str(&uniswap_v3_router)?,
            uniswap_v3_factory: Address::from_str(&uniswap_v3_factory)?,
            signer,
        })
    }
    
    /// generate signer from private key
    fn generate_signer_from_pk(private_key: String) -> Result<PrivateKeySigner> {
        let key_str = private_key.strip_prefix("0x").unwrap_or(&private_key);
        
        let wallet = PrivateKeySigner::from_str(key_str)
            .context("Invalid private key is provided. Failed to generate signer")?;
        
        let address = wallet.address();
        tracing::info!("Signer address generated: {:?}", address);
        
        Ok(wallet)
    }


    async fn create_provider(&self) -> Result<impl Provider +'static> {
        let provider = ProviderBuilder::new()
            .wallet(self.signer.clone())
            .connect(&self.rpc_url)
            .await
            .context("Failed to connect to RPC endpoint")?;
        Ok(provider)
    }

    pub async fn get_token_decimals(&self, token_address: Address) -> Result<u8> {
        let provider = self.create_provider().await?;
        balance::get_token_decimals(token_address, &provider).await
    }

    pub async fn get_eth_balance(&self, address: &str) -> Result<String> {
        let provider = self.create_provider().await?;
        balance::get_eth_balance(address, &provider).await
    }

    pub async fn get_token_balance(&self, token_address: &str, holder_address: &str) -> Result<String> {
        let provider = self.create_provider().await?;
        balance::get_token_balance(token_address, holder_address, &provider).await
    }

    pub async fn get_balance(&self, params: &BalanceQuery) -> Result<String> {
        let provider = self.create_provider().await?;
        balance::get_balance(params, &provider).await
    }

    pub async fn get_token_price(&self, token: &str, currency: Option<&str>) -> Result<String> {
        price::get_token_price(token, currency).await
    }

    pub async fn get_swap_quote(&self, params: &SwapParams) -> Result<SwapQuote> {
        let provider = self.create_provider().await?;
        swap::get_swap_quote(params, self.uniswap_v3_factory, &provider).await
    }

    pub async fn build_swap_transaction(&self, params: &SwapParams) -> Result<String> {
        let signer_address = self.signer.address();
        let provider = self.create_provider().await?;
        swap::build_swap_transaction(
            params,
            self.uniswap_v3_router,
            self.uniswap_v3_factory,
            signer_address,
            &provider,
        ).await
    }

    pub fn validate_swap_params(&self, params: &SwapParams) -> Result<()> {
        swap::validate_swap_params(params)
    }

    pub async fn get_uniswap_v3_pool_address(
        &self,
        token_a: Address,
        token_b: Address,
        fee: u64,
    ) -> Result<Address> {
        let provider = self.create_provider().await?;
        pool::get_uniswap_v3_pool_address(token_a, token_b, fee, self.uniswap_v3_factory, &provider).await
    }

    pub async fn get_pool_price(&self, pool_address: Address) -> Result<Decimal> {
        let provider = self.create_provider().await?;
        pool::get_pool_price(pool_address, &provider).await
    }

    pub async fn calculate_min_amount_out(
        &self,
        pool_address: Address,
        from_token: Address,
        to_token: Address,
        amount_in: Decimal,
        slippage_percentage: Decimal,
    ) -> Result<Decimal> {
        let provider = self.create_provider().await?;
        pool::calculate_min_amount_out(
            pool_address,
            from_token,
            to_token,
            amount_in,
            slippage_percentage,
            &provider,
        ).await
    }

    pub async fn check_token_balance_to_swap(&self, token_address: &str, user_address: Address, _amount_in: Decimal) -> Result<String> {
        let provider = self.create_provider().await?;
        swap::check_token_balance_to_swap(token_address, user_address, &provider).await
    }

    pub async fn check_token_allowance_to_swap(&self, token_address: Address, user_address: Address, requested_amount: alloy::primitives::U256) -> Result<String> {
        let provider = self.create_provider().await?;
        swap::check_token_allowance_to_swap(
            token_address,
            user_address,
            self.uniswap_v3_router,
            requested_amount,
            &provider,
        ).await
    }

    pub fn calculate_path(&self, from_token: Address, to_token: Address, fee: u64) -> alloy::primitives::Bytes {
        utils::calculate_path(from_token, to_token, fee)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::*;
    use rust_decimal::Decimal;

    const TEST_WALLET_ADDRESS: &str = "0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045";
    const USDC_ADDRESS: &str = "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48";
    const WETH_ADDRESS: &str = "0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2";
    #[fixture]
    async fn service() -> EthereumService {
        let config = Config::ethereum_default();
        EthereumService::init(config).await.unwrap()
    }

    // query balance test
    #[rstest]
    #[tokio::test]
    #[case(TEST_WALLET_ADDRESS.to_string(), None)]
    #[case(TEST_WALLET_ADDRESS.to_string(), Some(USDC_ADDRESS.to_string()))]
    async fn test_get_balance_success(
        #[future] service: EthereumService,
        #[case] address: String,
        #[case] token_address: Option<String>,

    ) {
        let service = service.await;
        let params = BalanceQuery {address, token_address};
        
        match service.get_balance(&params).await {
            Ok(balance) => println!("balance: {}", balance),
            Err(e) => println!("RPC not available: {}", e),
        }
    }
    #[rstest]
    #[tokio::test]
    async fn test_get_balance_invalid_address(#[future] service: EthereumService) {
        let service = service.await;
        
        let params = BalanceQuery {
            address: "invalid_address".to_string(),
            token_address: None,
        };
        
        let result = service.get_balance(&params).await;
        assert!(result.is_err());
    }
    // swap transaction test
    #[fixture]
    fn valid_swap_params() -> SwapParams {
        SwapParams {
            from_token: USDC_ADDRESS.to_string(),
            to_token: WETH_ADDRESS.to_string(),
            amount_in: "100".to_string(),
            slippage_tolerance: Some(Decimal::new(5, 1)), // 0.5
            recipient: None,
        }
    }

    #[rstest]
    #[tokio::test]
    async fn test_validate_swap_params_success(
        #[future] service: EthereumService,
        valid_swap_params: SwapParams,
    ) {
        let service = service.await;
        assert!(service.validate_swap_params(&valid_swap_params).is_ok());
    }
    #[rstest]
    #[tokio::test]
    async fn test_validate_swap_params_invalid(
        #[future] service: EthereumService,
    ) {
        let service = service.await;
        let invalid_params = SwapParams {
            from_token: "invalid".to_string(),
            to_token: WETH_ADDRESS.to_string(),
            amount_in: "100".to_string(),
            slippage_tolerance: None,
            recipient: None,
        };
        
        assert!(service.validate_swap_params(&invalid_params).is_err());
    }

    #[rstest]
    #[tokio::test]
    async fn test_build_swap_transaction_success(
        #[future] service: EthereumService,
        valid_swap_params: SwapParams,
    ) {
        let service = service.await;
        let result = service.build_swap_transaction(&valid_swap_params).await;
        
        match result {
            Ok(response) => println!("Swap response: {}", response),
            Err(e) => println!("Expected error for swap tests: {}", e),
        }
    }


    // token price test
    #[rstest]
    #[tokio::test]
    #[case("ETH", None)]
    #[case("USDC", None)]
    async fn test_get_token_price_success(
        #[future] service: EthereumService,
        #[case] token: &str,
        #[case] currency: Option<&str>,
    ) {
        let service = service.await;
        
        match service.get_token_price(token, currency).await {
            Ok(price) => {
                println!("{} price: {}", token, price);
            },
            Err(e) => println!("Failed: {}", e),
        }
    }

    #[rstest]
    #[tokio::test]
    async fn test_get_token_price_invalid(#[future] service: EthereumService) {
        let service = service.await;
        let result = service.get_token_price("INVALID TOKEN", None).await;
        assert!(result.is_err());
    }
}