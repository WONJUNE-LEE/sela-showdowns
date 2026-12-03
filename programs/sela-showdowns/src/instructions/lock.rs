use anchor_lang::prelude::*;

use crate::{
    constants::*,
    error::ShowdownError,
    events::Locked,
    pump::read_reserves,
    state::{PoolReserves, Showdown, Status, VoidReason},
};

/// Accounts for `lock` and `settle`: the keeper posts CoinGecko prices and the
/// program reads both pools.
#[derive(Accounts)]
pub struct PostPrices<'info> {
    #[account(address = KEEPER @ ShowdownError::NotKeeper)]
    pub keeper: Signer<'info>,
    #[account(mut)]
    pub showdown: Account<'info, Showdown>,
    /// CHECK: must be the stored pool; parsed by `pump::read_reserves`.
    #[account(address = showdown.pool_a @ ShowdownError::WrongPoolAccount)]
    pub pool_a: UncheckedAccount<'info>,
    /// CHECK: must be the stored vault; only its token amount is read.
    #[account(address = showdown.base_vault_a @ ShowdownError::WrongPoolAccount)]
    pub base_vault_a: UncheckedAccount<'info>,
    /// CHECK: must be the stored vault; only its token amount is read.
    #[account(address = showdown.quote_vault_a @ ShowdownError::WrongPoolAccount)]
    pub quote_vault_a: UncheckedAccount<'info>,
    /// CHECK: must be the stored pool; parsed by `pump::read_reserves`.
    #[account(address = showdown.pool_b @ ShowdownError::WrongPoolAccount)]
    pub pool_b: UncheckedAccount<'info>,
    /// CHECK: must be the stored vault; only its token amount is read.
    #[account(address = showdown.base_vault_b @ ShowdownError::WrongPoolAccount)]
    pub base_vault_b: UncheckedAccount<'info>,
    /// CHECK: must be the stored vault; only its token amount is read.
    #[account(address = showdown.quote_vault_b @ ShowdownError::WrongPoolAccount)]
    pub quote_vault_b: UncheckedAccount<'info>,
}

impl PostPrices<'_> {
    pub fn pool_reserves(&self) -> Result<(PoolReserves, PoolReserves)> {
        Ok((
            read_reserves(&self.pool_a, &self.base_vault_a, &self.quote_vault_a)?,
            read_reserves(&self.pool_b, &self.base_vault_b, &self.quote_vault_b)?,
        ))
    }
}

/// CoinGecko prices must be positive and stamped within `PRICE_MAX_AGE` of now.
pub fn check_prices(now: i64, price_a: u64, price_b: u64, price_ts: i64) -> Result<()> {
    require!(price_a > 0 && price_b > 0, ShowdownError::ZeroPrice);
    require!(
        now.abs_diff(price_ts) <= PRICE_MAX_AGE,
        ShowdownError::StalePrice
    );
    Ok(())
}

pub fn handle_lock(
    ctx: Context<PostPrices>,
    price_a: u64,
    price_b: u64,
    price_ts: i64,
) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let reserves = ctx.accounts.pool_reserves();
    let showdown = &mut ctx.accounts.showdown;

    require!(showdown.status == Status::Open, ShowdownError::WrongStatus);
    require!(
        showdown.lock_ts <= now && now <= showdown.lock_ts.saturating_add(LOCK_GRACE),
        ShowdownError::OutsideLockWindow
    );
    check_prices(now, price_a, price_b, price_ts)?;

    if showdown.total_a == 0 || showdown.total_b == 0 {
        showdown.status = Status::Void;
        showdown.void_reason = Some(VoidReason::OneSided);
    } else {
        let (pool_a, pool_b) = reserves?;
        showdown.start_price_a = price_a;
        showdown.start_price_b = price_b;
        showdown.start_price_ts = price_ts;
        showdown.start_pool_a = pool_a;
        showdown.start_pool_b = pool_b;
        showdown.status = Status::Live;
    }

    emit!(Locked {
        showdown: showdown.key(),
        status: showdown.status,
        void_reason: showdown.void_reason,
        price_a,
        price_b,
        price_ts,
        pool_a: showdown.start_pool_a,
        pool_b: showdown.start_pool_b,
    });
    Ok(())
}
