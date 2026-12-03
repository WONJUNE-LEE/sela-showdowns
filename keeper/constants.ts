// Pair-selection rules (the `pick` command) and keeper schedule. One place to tune them.

export const NETWORK = 'solana';
export const DEX = 'pumpswap';
export const WSOL = 'So11111111111111111111111111111111111111112';

/** The token's largest pool must be PumpSwap / WSOL with at least this much reserve, in USD. */
export const MIN_RESERVE_USD = 100_000;
/** Pool age in days. */
export const MIN_POOL_AGE_DAYS = 7;
/** 24 h volume of the pool, in USD. */
export const MIN_VOLUME_24H_USD = 50_000;
/** Top-10 holder share, in percent of supply; only checked when CoinGecko serves holders. */
export const MAX_TOP10_HOLDER_PERCENT = 40;
/** Two tokens may be paired when the larger 7-day realised volatility is at most this multiple of the smaller (±30%). */
export const MAX_VOLATILITY_RATIO = 1.3;
/** Hourly candles over 7 days. */
export const OHLCV_CANDLES = 168;
export const MIN_OHLCV_CANDLES = 160;
/** Megafilter pages (20 pools each) scanned per pick. */
export const MAX_CANDIDATE_PAGES = 3;

/** Showdown schedule: lock = next whole hour + LOCK_DELAY_HOURS h, end = lock + DURATION_HOURS h. */
export const LOCK_DELAY_HOURS = 1;
export const DURATION_HOURS = 24;
/** Concurrent showdowns (not yet final) the `run` loop keeps going. */
export const DEFAULT_CONCURRENT = 2;
/** Seconds between keeper ticks (each tick lists the program's accounts once): `KEEPER_TICK_SECONDS`, default 60. */
export const TICK_SECONDS = Number(process.env.KEEPER_TICK_SECONDS ?? 60) || 60;
