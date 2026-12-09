use anchor_lang::prelude::*;

use crate::state::{PoolReserves, Side, Status, VoidReason};

#[event]
pub struct ShowdownCreated {
    pub showdown: Pubkey,
    pub id: u64,
    pub token_a: Pubkey,
    pub token_b: Pubkey,
    pub pool_a: Pubkey,
    pub pool_b: Pubkey,
    pub lock_ts: i64,
    pub end_ts: i64,
}

#[event]
pub struct Entered {
    pub showdown: Pubkey,
    pub user: Pubkey,
    pub side: Side,
    pub amount: u64,
    /// The user's stake after this entry.
    pub entry_amount: u64,
}

#[event]
pub struct Locked {
    pub showdown: Pubkey,
    pub status: Status,
    pub void_reason: Option<VoidReason>,
    pub price_a: u64,
    pub price_b: u64,
    pub price_ts: i64,
    pub pool_a: PoolReserves,
    pub pool_b: PoolReserves,
}

#[event]
pub struct Settled {
    pub showdown: Pubkey,
    pub status: Status,
    pub void_reason: Option<VoidReason>,
    pub price_a: u64,
    pub price_b: u64,
    pub price_ts: i64,
    pub pool_a: PoolReserves,
    pub pool_b: PoolReserves,
}

#[event]
pub struct PaidOut {
    pub showdown: Pubkey,
    pub user: Pubkey,
    pub side: Side,
    /// USDC atoms sent to the user (0 for the losing side).
    pub amount: u64,
}

#[event]
pub struct Closed {
    pub showdown: Pubkey,
    pub id: u64,
    /// The final status, including a void by timeout.
    pub status: Status,
    pub void_reason: Option<VoidReason>,
    pub total_a: u64,
    pub total_b: u64,
    pub start_price_a: u64,
    pub start_price_b: u64,
    pub end_price_a: u64,
    pub end_price_b: u64,
    /// USDC atoms moved from the vault to the keeper.
    pub dust: u64,
}
