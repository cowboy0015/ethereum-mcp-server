use std::env;
use dotenv::dotenv;
use anyhow::Result;

#[derive(Debug, Clone)]
pub struct Config {
    pub rpc_url: String,
    pub uniswap_v3_router: String,
    pub uniswap_v3_factory: String,
    pub private_key: String,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        dotenv().ok();

        let rpc_url = env::var("ETHEREUM_RPC_URL")
            .unwrap_or_else(|_| "https://eth.llamarpc.com".to_string());

        let uniswap_v3_router = env::var("UNISWAP_V3_ROUTER")
            .unwrap_or_else(|_| "0x68b3465833fb72A70ecDF485E0e4C7bD8665Fc45".to_string());

        let uniswap_v3_factory = env::var("UNISWAP_V3_FACTORY")
            .unwrap_or_else(|_| "0x1F98431c8aD98523631AE4a59f267346ea31F984".to_string());

        let private_key = env::var("PRIVATE_KEY")?;

        Ok(Self {
            rpc_url,
            uniswap_v3_router,
            uniswap_v3_factory,
            private_key,
        })
    }

    pub fn ethereum_default() -> Self {
        Config {
            rpc_url: "https://eth.llamarpc.com".to_string(),
            uniswap_v3_router: "0x68b3465833fb72A70ecDF485E0e4C7bD8665Fc45".to_string(),
            uniswap_v3_factory: "0x1F98431c8aD98523631AE4a59f267346ea31F984".to_string(),
            private_key: "0x45ff7f5de016d7aa75787576efe1e58c972d22169277e587d4fa46dfa995a79b".to_string(),
        }
    }
}