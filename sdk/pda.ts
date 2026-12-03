import { PublicKey } from '@solana/web3.js';
import {
  ASSOCIATED_TOKEN_PROGRAM_ID,
  ENTRY_SEED,
  PROGRAM_ID,
  SHOWDOWN_SEED,
  TOKEN_PROGRAM_ID,
  USDC_MINT,
} from './constants.js';

const u64le = (n: bigint): Buffer => {
  const b = Buffer.alloc(8);
  b.writeBigUInt64LE(n);
  return b;
};

export function showdownPda(id: bigint, programId = PROGRAM_ID): PublicKey {
  return PublicKey.findProgramAddressSync([SHOWDOWN_SEED, u64le(id)], programId)[0];
}

export function entryPda(showdown: PublicKey, user: PublicKey, programId = PROGRAM_ID): PublicKey {
  return PublicKey.findProgramAddressSync([ENTRY_SEED, showdown.toBuffer(), user.toBuffer()], programId)[0];
}

/** Associated token account (classic SPL Token) of `owner` for `mint`; the owner may be a PDA. */
export function ata(owner: PublicKey, mint: PublicKey): PublicKey {
  return PublicKey.findProgramAddressSync(
    [owner.toBuffer(), TOKEN_PROGRAM_ID.toBuffer(), mint.toBuffer()],
    ASSOCIATED_TOKEN_PROGRAM_ID,
  )[0];
}

/** The USDC vault holding every stake of a showdown. */
export function vaultPda(showdown: PublicKey): PublicKey {
  return ata(showdown, USDC_MINT);
}
