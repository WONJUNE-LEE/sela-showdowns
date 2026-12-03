//! The effective-price formula (`pump::effective_quote_reserves`) checked on
//! the committed mainnet fixtures.

mod common;

use sela_showdowns::pump::effective_quote_reserves;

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
