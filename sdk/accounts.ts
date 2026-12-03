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

// Anchor names the keys of a decoded enum by lowerCamelCase variant: `{ settledA: {} }`.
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
    tokenA: r.tokenA as PublicKey,
    tokenB: r.tokenB as PublicKey,
    poolA: r.poolA as PublicKey,
    poolB: r.poolB as PublicKey,
    baseVaultA: r.baseVaultA as PublicKey,
    quoteVaultA: r.quoteVaultA as PublicKey,
    baseVaultB: r.baseVaultB as PublicKey,
    quoteVaultB: r.quoteVaultB as PublicKey,
    lockTs: Number(r.lockTs),
    endTs: Number(r.endTs),
    totalA: big(r.totalA),
    totalB: big(r.totalB),
    startPriceA: big(r.startPriceA),
    startPriceB: big(r.startPriceB),
    endPriceA: big(r.endPriceA),
    endPriceB: big(r.endPriceB),
    startPriceTs: Number(r.startPriceTs),
    endPriceTs: Number(r.endPriceTs),
    startPoolA: reserves(r.startPoolA),
    startPoolB: reserves(r.startPoolB),
    endPoolA: reserves(r.endPoolA),
    endPoolB: reserves(r.endPoolB),
    status: variant(r.status) as Status,
    voidReason: r.voidReason ? (variant(r.voidReason) as VoidReason) : null,
    bump: r.bump,
  };
}

export function decodeEntry(data: Buffer | Uint8Array): Entry {
  const r = coder.decode('Entry', Buffer.from(data)) as Raw;
  return {
    user: r.user as PublicKey,
    side: variant(r.side) as Side,
    amount: big(r.amount),
    rentPayer: r.rentPayer as PublicKey,
    bump: r.bump,
  };
}
