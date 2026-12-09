import { BN, BorshInstructionCoder } from '@anchor-lang/core';
import { PublicKey, TransactionInstruction } from '@solana/web3.js';
import { IDL } from './accounts.js';
import {
  ASSOCIATED_TOKEN_PROGRAM_ID,
  MAINNET_KEEPER,
  PROGRAM_ID,
  SYSTEM_PROGRAM_ID,
  TOKEN_PROGRAM_ID,
  USDC_MINT,
} from './constants.js';
import { entryPda, showdownPda, vaultPda } from './pda.js';
import type { Entry, Showdown, Side } from './types.js';

const coder = new BorshInstructionCoder(IDL);
const bn = (x: bigint | number) => new BN(x.toString());
const meta = (pubkey: PublicKey, isSigner: boolean, isWritable: boolean) => ({ pubkey, isSigner, isWritable });
const w = (k: PublicKey) => meta(k, false, true);
const r = (k: PublicKey) => meta(k, false, false);

export interface CreateShowdownParams {
  keeper: PublicKey;
  id: bigint;
  lockTs: number;
  endTs: number;
  tokenA: PublicKey;
  tokenB: PublicKey;
  poolA: PublicKey;
  poolB: PublicKey;
}

export function createShowdownIx(p: CreateShowdownParams, programId = PROGRAM_ID): TransactionInstruction {
  const showdown = showdownPda(p.id, programId);
  return new TransactionInstruction({
    programId,
    keys: [
      meta(p.keeper, true, true),
      w(showdown),
      r(p.tokenA),
      r(p.tokenB),
      r(p.poolA),
      r(p.poolB),
      r(USDC_MINT),
      w(vaultPda(showdown)),
      r(TOKEN_PROGRAM_ID),
      r(ASSOCIATED_TOKEN_PROGRAM_ID),
      r(SYSTEM_PROGRAM_ID),
    ],
    data: coder.encode('create_showdown', { id: bn(p.id), lock_ts: bn(p.lockTs), end_ts: bn(p.endTs) }),
  });
}

export interface EnterParams {
  user: PublicKey;
  /** Pays the entry's rent; may be the user. */
  payer: PublicKey;
  showdownId: bigint;
  side: Side;
  amount: bigint;
  userUsdc: PublicKey;
}

export function enterIx(p: EnterParams, programId = PROGRAM_ID): TransactionInstruction {
  const showdown = showdownPda(p.showdownId, programId);
  return new TransactionInstruction({
    programId,
    keys: [
      meta(p.user, true, false),
      meta(p.payer, true, true),
      w(showdown),
      w(entryPda(showdown, p.user, programId)),
      w(p.userUsdc),
      w(vaultPda(showdown)),
      r(USDC_MINT),
      r(TOKEN_PROGRAM_ID),
      r(SYSTEM_PROGRAM_ID),
    ],
    data: coder.encode('enter', { side: p.side === 'A' ? { A: {} } : { B: {} }, amount: bn(p.amount) }),
  });
}

export interface PostPricesParams {
  keeper: PublicKey;
  showdown: Showdown;
  /** USD x 1e12 */
  priceA: bigint;
  priceB: bigint;
  /** CoinGecko's timestamp for the prices, unix seconds. */
  priceTs: number;
}

function postPricesIx(name: 'lock' | 'settle', p: PostPricesParams, programId: PublicKey): TransactionInstruction {
  const s = p.showdown;
  return new TransactionInstruction({
    programId,
    keys: [
      meta(p.keeper, true, false),
      w(showdownPda(s.id, programId)),
      r(s.poolA),
      r(s.baseVaultA),
      r(s.quoteVaultA),
      r(s.poolB),
      r(s.baseVaultB),
      r(s.quoteVaultB),
    ],
    data: coder.encode(name, { price_a: bn(p.priceA), price_b: bn(p.priceB), price_ts: bn(p.priceTs) }),
  });
}

export const lockIx = (p: PostPricesParams, programId = PROGRAM_ID) => postPricesIx('lock', p, programId);
export const settleIx = (p: PostPricesParams, programId = PROGRAM_ID) => postPricesIx('settle', p, programId);

export interface PayoutParams {
  showdownId: bigint;
  entry: Entry;
  /** A USDC token account owned by `entry.user`. */
  userUsdc: PublicKey;
}

/** Anyone may send it; it pays the entry out (or nothing) and returns the rent to `entry.rentPayer`. */
export function payoutIx(p: PayoutParams, programId = PROGRAM_ID): TransactionInstruction {
  const showdown = showdownPda(p.showdownId, programId);
  return new TransactionInstruction({
    programId,
    keys: [
      r(showdown),
      w(entryPda(showdown, p.entry.user, programId)),
      w(p.entry.rentPayer),
      w(p.userUsdc),
      w(vaultPda(showdown)),
      r(USDC_MINT),
      r(TOKEN_PROGRAM_ID),
    ],
    data: coder.encode('payout', {}),
  });
}

export interface CloseShowdownParams {
  id: bigint;
  /** The keeper's USDC token account; it gets the vault's dust. */
  keeperUsdc: PublicKey;
  /** Defaults to the mainnet keeper. */
  keeper?: PublicKey;
}

/**
 * Keeper only. Once the showdown is final and every entry is paid out, moves the vault's dust (under
 * CLOSE_DUST_MAX atoms) to `keeperUsdc` and closes the vault and the showdown, their rent to the keeper.
 */
export function closeShowdownIx(p: CloseShowdownParams, programId = PROGRAM_ID): TransactionInstruction {
  const showdown = showdownPda(p.id, programId);
  return new TransactionInstruction({
    programId,
    keys: [
      meta(p.keeper ?? MAINNET_KEEPER, true, true),
      w(showdown),
      w(vaultPda(showdown)),
      w(p.keeperUsdc),
      r(USDC_MINT),
      r(TOKEN_PROGRAM_ID),
    ],
    data: coder.encode('close_showdown', {}),
  });
}
