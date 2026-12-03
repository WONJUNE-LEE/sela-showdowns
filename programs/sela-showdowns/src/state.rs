use anchor_lang::prelude::*;

use crate::constants::{LOCK_GRACE, SETTLE_GRACE};

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug, InitSpace)]
pub enum Side {
    A,
    B,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug, InitSpace)]
pub enum Status {
    /// Taking entries until `lock_ts`.
    Open,
    /// Locked with start prices; waiting for `end_ts`.
    Live,
    SettledA,
    SettledB,
    /// Everyone is refunded.
    Void,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug, InitSpace)]
pub enum VoidReason {
    /// One side had no entries at lock.
    OneSided,
    /// CoinGecko and the PumpSwap pools picked different winners (or the pools tied).
    Disagree,
    /// Both tokens moved by exactly the same ratio on CoinGecko.
    Tie,
}

/// A PumpSwap pool's reserves as the AMM trades at them, in raw atoms:
/// `base` = base vault amount, `quote` = effective quote reserves in lamports
/// (see `pump::effective_quote_reserves`). Price = quote / base.
#[derive(
    AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq, Debug, Default, InitSpace,
)]
pub struct PoolReserves {
    pub base: u64,
    pub quote: u64,
}

/// One "token A vs token B" showdown. PDA `["showdown", id (u64 LE)]`.
///
/// CoinGecko prices are USD per whole token, scaled by 1e12
/// (1 USD = 1_000_000_000_000). Only ratios of prices are used.
#[account]
#[derive(InitSpace)]
pub struct Showdown {
    pub id: u64,
    pub token_a: Pubkey,
    pub token_b: Pubkey,
    pub pool_a: Pubkey,
    pub pool_b: Pubkey,
    pub base_vault_a: Pubkey,
    pub quote_vault_a: Pubkey,
    pub base_vault_b: Pubkey,
    pub quote_vault_b: Pubkey,
    pub lock_ts: i64,
    pub end_ts: i64,
    /// USDC atoms staked on each side.
    pub total_a: u64,
    pub total_b: u64,
    pub start_price_a: u64,
    pub start_price_b: u64,
    pub end_price_a: u64,
    pub end_price_b: u64,
    /// CoinGecko timestamps of the start and end prices.
    pub start_price_ts: i64,
    pub end_price_ts: i64,
    pub start_pool_a: PoolReserves,
    pub start_pool_b: PoolReserves,
    pub end_pool_a: PoolReserves,
    pub end_pool_b: PoolReserves,
    pub status: Status,
    pub void_reason: Option<VoidReason>,
    pub bump: u8,
}

impl Showdown {
    /// The stored status, except that a showdown the keeper failed to lock or
    /// settle in time counts as void.
    pub fn effective_status(&self, now: i64) -> Status {
        match self.status {
            Status::Open if now > self.lock_ts.saturating_add(LOCK_GRACE) => Status::Void,
            Status::Live if now > self.end_ts.saturating_add(SETTLE_GRACE) => Status::Void,
            status => status,
        }
    }
}

/// One user's stake in a showdown. PDA `["entry", showdown, user]`.
#[account]
#[derive(InitSpace)]
pub struct Entry {
    pub user: Pubkey,
    pub side: Side,
    /// USDC atoms staked.
    pub amount: u64,
    /// Paid the rent for this account; gets it back when the entry is paid out.
    pub rent_payer: Pubkey,
    pub bump: u8,
}
