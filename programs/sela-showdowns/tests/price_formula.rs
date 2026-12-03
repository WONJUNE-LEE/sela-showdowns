//! The effective-price formula (`pump::effective_quote_reserves`) checked on
//! the committed mainnet fixtures.

mod common;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use sela_showdowns::{math::mul_wide, pump::effective_quote_reserves};

fn u64_at(data: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(data[at..at + 8].try_into().unwrap())
}

fn decode(acc: &serde_json::Value) -> Vec<u8> {
    BASE64.decode(acc["data"].as_str().unwrap()).unwrap()
}

/// Replays each pool's latest real buy: with the effective quote reserves the
/// constant-product curve gives the base amount the AMM actually paid out.
#[test]
fn effective_reserves_replay_a_real_buy() {
    for pool in common::fixtures()["pools"].as_array().unwrap() {
        let buy = &pool["latest_buy"];
        let base = u128::from(buy["pool_base_token_reserves"].as_u64().unwrap());
        let vault = buy["pool_quote_token_reserves"].as_u64().unwrap();
        let virtual_quote: i128 = buy["virtual_quote_reserves"]
            .as_str()
            .unwrap()
            .parse()
            .unwrap();
        // Net of fees: the smaller of the two, whichever buy instruction ran.
        let quote_in = u128::from(
            buy["quote_amount_in"]
                .as_u64()
                .unwrap()
                .min(buy["user_quote_amount_in"].as_u64().unwrap()),
        );
        let base_out = u128::from(buy["base_amount_out"].as_u64().unwrap());

        let quote = u128::from(effective_quote_reserves(vault, virtual_quote).unwrap());
        let predicted = base * quote_in / (quote + quote_in);
        assert!(
            predicted.abs_diff(base_out) * 10_000 <= base_out,
            "{}: {predicted} vs {base_out}",
            pool["name"]
        );
    }
}

/// Spot price in SOL per whole token vs GeckoTerminal's price, within 50 bps.
/// GeckoTerminal reports the last trade's execution price, which sits about a
/// fee away from spot, so this is a coarse sanity check.
#[test]
fn spot_price_matches_geckoterminal() {
    for pool in common::fixtures()["pools"].as_array().unwrap() {
        let pool_data = decode(&pool["pool"]);
        let virtual_quote = i128::from_le_bytes(pool_data[245..261].try_into().unwrap());
        let base = u128::from(u64_at(&decode(&pool["base_vault"]), 64));
        let quote =
            effective_quote_reserves(u64_at(&decode(&pool["quote_vault"]), 64), virtual_quote)
                .unwrap();
        let decimals = pool["base_decimals"].as_u64().unwrap() as u32;

        // GeckoTerminal price as an integer fraction n / 10^k (k <= 18).
        let text = pool["geckoterminal_base_price_in_sol"].as_str().unwrap();
        let (int, frac) = text.split_once('.').unwrap_or((text, ""));
        let frac = &frac[..frac.len().min(18)];
        let k = frac.len() as u32;
        let n = int.parse::<u128>().unwrap() * 10u128.pow(k) + frac.parse::<u128>().unwrap_or(0);

        // spot = quote * 10^decimals / (base * 10^9); compare spot * 10^k with n.
        let spot = mul_wide(
            u128::from(quote) * 10u128.pow(decimals),
            10u128.pow(k) * 10_000,
        );
        let low = mul_wide(base * 1_000_000_000, n * 9_950);
        let high = mul_wide(base * 1_000_000_000, n * 10_050);
        assert!(
            low <= spot && spot <= high,
            "{} is more than 50 bps from GeckoTerminal",
            pool["name"]
        );
    }
}
