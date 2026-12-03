import { BorshAccountsCoder, type Idl } from '@anchor-lang/core';
import type { PublicKey } from '@solana/web3.js';
import idl from './idl/sela_showdowns.json' with { type: 'json' };
import type { Entry, PoolReserves, Showdown, Side, Status, VoidReason } from './types.js';

export const IDL = idl as unknown as Idl;
const coder = new BorshAccountsCoder(IDL);

/** The 8-byte Anchor discriminator of an account type, from the IDL. */
export function discriminator(name: 'Showdown' | 'Entry'): Buffer {
  const acc = (idl.accounts as { name: string; discriminator: number[] }[]).find((a) => a.name === name);
  if (!acc) throw new Error(`no ${name} account in the IDL`);
  return Buffer.from(acc.discriminator);
}

// Decoded fields are snake_case as in the IDL and enums are `{ SettledA: {} }`.
const variant = (e: Record<string, unknown>): string => {
  const k = Object.keys(e)[0]!;
  return k[0]!.toUpperCase() + k.slice(1);
};

type Raw = Record<string, any>;
const big = (x: { toString(): string }): bigint => BigInt(x.toString());
const reserves = (r: Raw): PoolReserves => ({ base: big(r.base), quote: big(r.quote) });

export function decodeShowdown(data: Buffer | Uint8Array): Showdown {
  const r = coder.decode('Showdown', Buffer.from(data)) as Raw;
  return {
    id: big(r.id),
    tokenA: r.token_a as PublicKey,
    tokenB: r.token_b as PublicKey,
    poolA: r.pool_a as PublicKey,
    poolB: r.pool_b as PublicKey,
    baseVaultA: r.base_vault_a as PublicKey,
    quoteVaultA: r.quote_vault_a as PublicKey,
    baseVaultB: r.base_vault_b as PublicKey,
    quoteVaultB: r.quote_vault_b as PublicKey,
    lockTs: Number(r.lock_ts),
    endTs: Number(r.end_ts),
    totalA: big(r.total_a),
    totalB: big(r.total_b),
    startPriceA: big(r.start_price_a),
    startPriceB: big(r.start_price_b),
    endPriceA: big(r.end_price_a),
    endPriceB: big(r.end_price_b),
    startPriceTs: Number(r.start_price_ts),
    endPriceTs: Number(r.end_price_ts),
    startPoolA: reserves(r.start_pool_a),
    startPoolB: reserves(r.start_pool_b),
    endPoolA: reserves(r.end_pool_a),
    endPoolB: reserves(r.end_pool_b),
    status: variant(r.status) as Status,
    voidReason: r.void_reason ? (variant(r.void_reason) as VoidReason) : null,
    bump: r.bump,
  };
}

export function decodeEntry(data: Buffer | Uint8Array): Entry {
  const r = coder.decode('Entry', Buffer.from(data)) as Raw;
  return {
    user: r.user as PublicKey,
    side: variant(r.side) as Side,
    amount: big(r.amount),
    rentPayer: r.rent_payer as PublicKey,
    bump: r.bump,
  };
}
