use anchor_lang::prelude::*;

#[cfg(not(any(feature = "localnet", feature = "mainnet")))]
compile_error!("build with exactly one of the features `localnet` or `mainnet`");
#[cfg(all(feature = "localnet", feature = "mainnet"))]
compile_error!("the features `localnet` and `mainnet` are mutually exclusive");

/// The only key that may create showdowns and post prices.
///
/// TEST ONLY: its keypair is committed at `tests/keys/test-only-keeper.json`.
#[cfg(feature = "localnet")]
pub const KEEPER: Pubkey = pubkey!("8sX6wBHQK2jcdzoYcqm5kuDLxsMjcgoNbTfz8d3Rgf4s");

/// The only key that may create showdowns and post prices.
// TODO: set the real keeper key before deploying.
#[cfg(feature = "mainnet")]
pub const KEEPER: Pubkey = pubkey!("11111111111111111111111111111111");

/// USDC (classic SPL Token, 6 decimals).
pub const USDC_MINT: Pubkey = pubkey!("EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v");

/// Stake limits, in USDC atoms (1 USDC = 1_000_000).
pub const MIN_STAKE: u64 = 1_000_000;
pub const MAX_USER_STAKE: u64 = 10_000_000;
pub const MAX_TOTAL_STAKE: u64 = 500_000_000;

/// Seconds after `lock_ts` during which the keeper may lock; after that the
/// showdown counts as void.
pub const LOCK_GRACE: i64 = 3_600;
/// Seconds after `end_ts` during which the keeper may settle; after that the
/// showdown counts as void.
pub const SETTLE_GRACE: i64 = 86_400;
/// Largest allowed gap, in seconds, between the CoinGecko price timestamp and
/// the on-chain clock.
pub const PRICE_MAX_AGE: u64 = 300;

pub const SHOWDOWN_SEED: &[u8] = b"showdown";
pub const ENTRY_SEED: &[u8] = b"entry";
