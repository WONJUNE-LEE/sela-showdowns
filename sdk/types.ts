import type { PublicKey } from '@solana/web3.js';

export type Side = 'A' | 'B';
export type Status = 'Open' | 'Live' | 'SettledA' | 'SettledB' | 'Void';
export type VoidReason = 'OneSided' | 'Disagree' | 'Tie';

/** Pool reserves as the AMM trades at them, raw atoms. Price = quote / base. */
export interface PoolReserves {
  base: bigint;
  quote: bigint;
}

export interface Showdown {
  id: bigint;
  tokenA: PublicKey;
  tokenB: PublicKey;
  poolA: PublicKey;
  poolB: PublicKey;
  baseVaultA: PublicKey;
  quoteVaultA: PublicKey;
  baseVaultB: PublicKey;
  quoteVaultB: PublicKey;
  lockTs: number;
  endTs: number;
  totalA: bigint;
  totalB: bigint;
  /** USD x 1e12 */
  startPriceA: bigint;
  startPriceB: bigint;
  endPriceA: bigint;
  endPriceB: bigint;
  startPriceTs: number;
  endPriceTs: number;
  startPoolA: PoolReserves;
  startPoolB: PoolReserves;
  endPoolA: PoolReserves;
  endPoolB: PoolReserves;
  status: Status;
  voidReason: VoidReason | null;
  bump: number;
}

export interface Entry {
  user: PublicKey;
  side: Side;
  amount: bigint;
  rentPayer: PublicKey;
  bump: number;
}
