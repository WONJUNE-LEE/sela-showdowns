import { PublicKey, type Connection } from '@solana/web3.js';
import { PUMPSWAP_PROGRAM_ID, WSOL_MINT } from './constants.js';
import type { PoolReserves } from './types.js';

// Byte offsets in a PumpSwap `Pool` account; same as programs/sela-showdowns/src/pump.rs.
const POOL_DISCRIMINATOR = Buffer.from([241, 154, 109, 4, 17, 177, 109, 188]);
const BASE_MINT = 43;
const QUOTE_MINT = 75;
const BASE_VAULT = 139;
const QUOTE_VAULT = 171;
const VIRTUAL_QUOTE_RESERVES = 245;
const POOL_MIN_LEN = QUOTE_VAULT + 32;
const TOKEN_AMOUNT = 64;

export interface PumpPool {
  baseMint: PublicKey;
  quoteMint: PublicKey;
  baseVault: PublicKey;
  quoteVault: PublicKey;
  /** Signed; 0 on older, shorter pools. */
  virtualQuoteReserves: bigint;
}

/** Parses a PumpSwap pool account, or returns why the program would reject it. */
export function parsePumpPool(owner: PublicKey, data: Buffer): PumpPool | { error: string } {
  if (!owner.equals(PUMPSWAP_PROGRAM_ID)) return { error: `owner is ${owner.toBase58()}, not PumpSwap` };
  if (data.length < POOL_MIN_LEN || !data.subarray(0, 8).equals(POOL_DISCRIMINATOR)) {
    return { error: 'not a PumpSwap Pool account (discriminator or length)' };
  }
  const key = (at: number) => new PublicKey(data.subarray(at, at + 32));
  return {
    baseMint: key(BASE_MINT),
    quoteMint: key(QUOTE_MINT),
    baseVault: key(BASE_VAULT),
    quoteVault: key(QUOTE_VAULT),
    virtualQuoteReserves:
      data.length >= VIRTUAL_QUOTE_RESERVES + 16 ? data.readBigUInt64LE(VIRTUAL_QUOTE_RESERVES) + (data.readBigInt64LE(VIRTUAL_QUOTE_RESERVES + 8) << 64n) : 0n,
  };
}

/**
 * Reads a pool and checks what `create_showdown` checks: owner, discriminator,
 * base mint = `token`, quote mint = WSOL. Returns the pool or a reason it is refused.
 */
export async function readPumpPoolFor(
  connection: Connection,
  pool: PublicKey,
  token: PublicKey,
): Promise<PumpPool | { error: string }> {
  const info = await connection.getAccountInfo(pool, 'confirmed');
  if (!info) return { error: 'pool account does not exist' };
  const parsed = parsePumpPool(info.owner, info.data);
  if ('error' in parsed) return parsed;
  if (!parsed.baseMint.equals(token)) return { error: `pool base mint is ${parsed.baseMint.toBase58()}, not the token` };
  if (!parsed.quoteMint.equals(WSOL_MINT)) return { error: `pool quote mint is ${parsed.quoteMint.toBase58()}, not WSOL` };
  return parsed;
}

/** quote vault amount + virtual_quote_reserves, or null if out of range (the program's rule). */
export function effectiveQuoteReserves(quoteVaultAmount: bigint, virtualQuoteReserves: bigint): bigint | null {
  const sum = quoteVaultAmount + virtualQuoteReserves;
  return sum >= 0n && sum < 1n << 64n ? sum : null;
}

/** `amount` of an SPL Token / Token-2022 account. */
export const tokenAmount = (data: Buffer): bigint => data.readBigUInt64LE(TOKEN_AMOUNT);

/** The reserves the program reads at lock and settle, from raw account data. */
export function poolReserves(pool: PumpPool, baseVaultData: Buffer, quoteVaultData: Buffer): PoolReserves | null {
  const base = tokenAmount(baseVaultData);
  const quote = effectiveQuoteReserves(tokenAmount(quoteVaultData), pool.virtualQuoteReserves);
  return quote === null || base === 0n || quote === 0n ? null : { base, quote };
}
