import type { Connection, PublicKey } from '@solana/web3.js';
import bs58 from 'bs58';
import { decodeEntry, decodeShowdown, discriminator } from './accounts.js';
import { PROGRAM_ID } from './constants.js';
import { entryPda } from './pda.js';
import type { Entry, Showdown } from './types.js';

// 8-byte discriminator + Entry::INIT_SPACE (32 + 1 + 8 + 32 + 1).
const ENTRY_ACCOUNT_SIZE = 82;

export interface ShowdownAccount {
  address: PublicKey;
  showdown: Showdown;
}
export interface EntryAccount {
  address: PublicKey;
  entry: Entry;
}

/** Every showdown of the program, by getProgramAccounts with a discriminator memcmp. */
export async function listShowdowns(connection: Connection, programId = PROGRAM_ID): Promise<ShowdownAccount[]> {
  const accounts = await connection.getProgramAccounts(programId, {
    commitment: 'confirmed',
    filters: [{ memcmp: { offset: 0, bytes: bs58.encode(discriminator('Showdown')) } }],
  });
  return accounts
    .map(({ pubkey, account }) => ({ address: pubkey, showdown: decodeShowdown(account.data) }))
    .sort((a, b) => (a.showdown.id < b.showdown.id ? -1 : 1));
}

/** Every entry of the program (discriminator + size filters). */
export async function listAllEntries(connection: Connection, programId = PROGRAM_ID): Promise<EntryAccount[]> {
  const accounts = await connection.getProgramAccounts(programId, {
    commitment: 'confirmed',
    filters: [
      { dataSize: ENTRY_ACCOUNT_SIZE },
      { memcmp: { offset: 0, bytes: bs58.encode(discriminator('Entry')) } },
    ],
  });
  return accounts.map(({ pubkey, account }) => ({ address: pubkey, entry: decodeEntry(account.data) }));
}

/**
 * The entries of one showdown. An Entry account does not store its showdown, so a memcmp
 * cannot select by showdown: this reads every entry of the program and keeps those whose
 * address is the PDA of (showdown, entry.user).
 */
export async function listEntries(
  connection: Connection,
  showdown: PublicKey,
  programId = PROGRAM_ID,
): Promise<EntryAccount[]> {
  const all = await listAllEntries(connection, programId);
  return all.filter(({ address, entry }) => entryPda(showdown, entry.user, programId).equals(address));
}

/**
 * The next free showdown id: one above the highest in use (0 when there is none). Do not use this once
 * markets can be closed: a closed id must never be re-created. After the lazy-markets upgrade the Sela
 * worker creates markets with `lock_ts * 10 + slot` ids.
 */
export async function nextShowdownId(connection: Connection, programId = PROGRAM_ID): Promise<bigint> {
  const all = await listShowdowns(connection, programId);
  return all.reduce((max, { showdown }) => (showdown.id >= max ? showdown.id + 1n : max), 0n);
}
