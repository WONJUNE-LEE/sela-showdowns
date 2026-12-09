//! Sela Showdowns: user-vs-user USDC pools on "token A vs token B: which rises
//! more between lock and end".
//!
//! A keeper creates each showdown and posts CoinGecko prices at lock and at
//! settle. The program reads the two PumpSwap pools (both quoted in WSOL) at the
//! same moments. CoinGecko decides the winner only if the pools agree on it;
//! otherwise the showdown is void and everyone is refunded. Winners share the
//! losing side pro rata. There are no fees and no admin.

pub mod constants;
pub mod error;
pub mod events;
pub mod instructions;
pub mod math;
pub mod pump;
pub mod state;

use anchor_lang::prelude::*;

pub use constants::*;
pub use instructions::*;
pub use state::*;

declare_id!("7UMbXnCUJGY3chDe9uxEi6AorFcA4R39rbhoaaX7VbeL");

#[program]
pub mod sela_showdowns {
    use super::*;

    /// Keeper only. Opens a showdown between the base tokens of two PumpSwap/WSOL pools.
    pub fn create_showdown(
        ctx: Context<CreateShowdown>,
        id: u64,
        lock_ts: i64,
        end_ts: i64,
    ) -> Result<()> {
        instructions::create_showdown::handle_create_showdown(ctx, id, lock_ts, end_ts)
    }

    /// Stakes `amount` USDC atoms on `side` before `lock_ts`.
    pub fn enter(ctx: Context<Enter>, side: Side, amount: u64) -> Result<()> {
        instructions::enter::handle_enter(ctx, side, amount)
    }

    /// Keeper only. Records the start prices (USD x 1e12) and pool reserves.
    pub fn lock(ctx: Context<PostPrices>, price_a: u64, price_b: u64, price_ts: i64) -> Result<()> {
        instructions::lock::handle_lock(ctx, price_a, price_b, price_ts)
    }

    /// Keeper only. Records the end prices and picks the winner, or voids.
    pub fn settle(
        ctx: Context<PostPrices>,
        price_a: u64,
        price_b: u64,
        price_ts: i64,
    ) -> Result<()> {
        instructions::settle::handle_settle(ctx, price_a, price_b, price_ts)
    }

    /// Pays one entry out (refund, winnings or nothing) and closes it.
    pub fn payout(ctx: Context<Payout>) -> Result<()> {
        instructions::payout::handle_payout(ctx)
    }

    /// Keeper only. Once a showdown is final and its vault holds under
    /// `CLOSE_DUST_MAX` atoms, moves the dust to the keeper and closes the
    /// vault and the showdown (rent to the keeper).
    pub fn close_showdown(ctx: Context<CloseShowdown>) -> Result<()> {
        instructions::close_showdown::handle_close_showdown(ctx)
    }
}
