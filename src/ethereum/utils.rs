use alloy::primitives::{Address, Bytes, U256};
use rust_decimal::Decimal;

pub fn power_of_10(power: i32) -> Decimal {
    let mut result = Decimal::from(1u64);
    let base = Decimal::from(10u64);
    for _ in 0..power {
        result *= base;
    }
    result
}

pub fn calculate_path(from_token: Address, to_token: Address, fee: u64) -> Bytes {
    let fee = fee as u32;
    let mut path_vec = Vec::with_capacity(20 + 3 + 20);
    path_vec.extend_from_slice(from_token.as_slice());
    let fee_bytes = fee.to_be_bytes();
    path_vec.extend_from_slice(&fee_bytes[1..]); // u64 -> 8 bytes, take last 3 bytes
    path_vec.extend_from_slice(to_token.as_slice());
    
    Bytes::copy_from_slice(&path_vec)
}

pub fn wei_to_eth(wei: &U256) -> String {
    if wei.is_zero() {
        return "0".to_string();
    }
    
    let wei_str = wei.to_string();
    let len = wei_str.len();
    
    if len <= 18 {
        let padded = format!("{:0>18}", wei_str);
        let result = format!("0.{}", padded.trim_end_matches('0'));
        if result == "0." {
            "0".to_string()
        } else {
            result
        }
    } else {
        let integral = &wei_str[..len - 18];
        let decimal = &wei_str[len - 18..];
        let trimmed_decimal = decimal.trim_end_matches('0');
        
        if trimmed_decimal.is_empty() {
            integral.to_string()
        } else {
            format!("{}.{}", integral, trimmed_decimal)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;
    
    #[rstest]
    #[case(U256::from(1_000_000_000_000_000_000u64), "1")]
    #[case(U256::from(1_000_000_000_000_000u64), "0.001")]
    #[case(U256::from(0u64), "0")]
    fn test_wei_to_eth(#[case] wei: U256, #[case] expected: &str) {
        assert_eq!(wei_to_eth(&wei), expected);
    }

    #[rstest]
    #[case(
        "0xfdffb411c4a70aa7c95d5c981a6fb4da867e1111",
        "0x8d0d000ee44948fc98c9b98a4fa4921476f08b0d",
        100u64,
        "0xfdffb411c4a70aa7c95d5c981a6fb4da867e11110000648d0d000ee44948fc98c9b98a4fa4921476f08b0d"
    )]
    fn test_calculate_path(
        #[case] token1_str: &str,
        #[case] token2_str: &str,
        #[case] fee: u64,
        #[case] expected_path: &str,
    ) {
        let token1: Address = token1_str.parse().unwrap();
        let token2: Address = token2_str.parse().unwrap();
        
        let path = calculate_path(token1, token2, fee);
        assert_eq!(path.to_string(), expected_path.to_string());
    }
}

