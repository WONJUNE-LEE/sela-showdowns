import { PublicKey } from '@solana/web3.js';

export const PROGRAM_ID = new PublicKey('7UMbXnCUJGY3chDe9uxEi6AorFcA4R39rbhoaaX7VbeL');
export const USDC_MINT = new PublicKey('EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v');
export const WSOL_MINT = new PublicKey('So11111111111111111111111111111111111111112');
export const PUMPSWAP_PROGRAM_ID = new PublicKey('pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA');
export const TOKEN_PROGRAM_ID = new PublicKey('TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA');
export const ASSOCIATED_TOKEN_PROGRAM_ID = new PublicKey('ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL');
export const SYSTEM_PROGRAM_ID = new PublicKey('11111111111111111111111111111111');

export const SHOWDOWN_SEED = Buffer.from('showdown');
export const ENTRY_SEED = Buffer.from('entry');

/** Mirrors programs/sela-showdowns/src/constants.rs. Times in seconds, stakes in USDC atoms. */
export const LOCK_GRACE = 3_600;
export const SETTLE_GRACE = 86_400;
export const PRICE_MAX_AGE = 300;
export const MIN_STAKE = 1_000_000n;
export const MAX_USER_STAKE = 10_000_000n;
export const MAX_TOTAL_STAKE = 500_000_000n;

/** CoinGecko USD prices are posted as USD x 1e12. */
export const PRICE_SCALE = 1_000_000_000_000n;
