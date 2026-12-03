use anchor_lang::prelude::*;

use crate::{
    constants::*,
    error::ShowdownError,
    events::Settled,
    instructions::lock::{check_prices, PostPrices},
    math::compare_ratios,
    state::{PoolReserves, Status, VoidReason},
};
use core::cmp::Ordering;

/// Which token rose more on the pools: compares quote/base price growth of A
/// with that of B. Both pools are quoted in WSOL, so the SOL price cancels and
/// the token decimals cancel too.
///
/// growth = (end.quote / end.base) / (start.quote / start.base)
///        = (end.quote * start.base) / (end.base * start.quote)
fn compare_pool_growth(
    start_a: PoolReserves,
    end_a: PoolReserves,
    start_b: PoolReserves,
    end_b: PoolReserves,
) -> Ordering {
    let wide = |x: u64, y: u64| u128::from(x) * u128::from(y);
    compare_ratios(
        wide(end_a.quote, start_a.base),
        wide(end_a.base, start_a.quote),
        wide(end_b.quote, start_b.base),
        wide(end_b.base, start_b.quote),
    )
}

pub fn handle_settle(
    ctx: Context<PostPrices>,
    price_a: u64,
    price_b: u64,
    price_ts: i64,
) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let (pool_a, pool_b) = ctx.accounts.pool_reserves()?;
    let showdown = &mut ctx.accounts.showdown;

    require!(showdown.status == Status::Live, ShowdownError::WrongStatus);
    require!(
        showdown.end_ts <= now && now <= showdown.end_ts.saturating_add(SETTLE_GRACE),
        ShowdownError::OutsideSettleWindow
    );
    check_prices(now, price_a, price_b, price_ts)?;

    showdown.end_price_a = price_a;
    showdown.end_price_b = price_b;
    showdown.end_price_ts = price_ts;
    showdown.end_pool_a = pool_a;
    showdown.end_pool_b = pool_b;

    // CoinGecko growth: end_a / start_a vs end_b / start_b.
    let by_coingecko = compare_ratios(
        price_a.into(),
        showdown.start_price_a.into(),
        price_b.into(),
        showdown.start_price_b.into(),
    );
    let by_pools =
        compare_pool_growth(showdown.start_pool_a, pool_a, showdown.start_pool_b, pool_b);

    (showdown.status, showdown.void_reason) = match by_coingecko {
        Ordering::Equal => (Status::Void, Some(VoidReason::Tie)),
        winner if winner != by_pools => (Status::Void, Some(VoidReason::Disagree)),
        Ordering::Greater => (Status::SettledA, None),
        Ordering::Less => (Status::SettledB, None),
    };

    emit!(Settled {
        showdown: showdown.key(),
        status: showdown.status,
        void_reason: showdown.void_reason,
        price_a,
        price_b,
        price_ts,
        pool_a,
        pool_b,
    });
    Ok(())
}
