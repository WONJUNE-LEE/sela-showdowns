import { existsSync, readFileSync } from 'node:fs';
import { FailedTransactionMetadata, LiteSVM } from 'litesvm';
import {
  AccountRole,
  address,
  appendTransactionMessageInstructions,
  compileTransaction,
  createTransactionMessage,
  getAddressFromPublicKey,
  lamports,
  pipe,
  setTransactionMessageFeePayer,
  signTransaction,
  type Instruction,
} from '@solana/kit';
import { PublicKey, type TransactionInstruction } from '@solana/web3.js';
import { TOKEN_PROGRAM_ID, tokenAmount } from '../sdk/index.js';

/** A signer for LiteSVM transactions: a CryptoKeyPair plus its address. */
export interface Wallet {
  kp: CryptoKeyPair;
  address: string;
  pubkey: PublicKey;
}

export async function wallet(kp: CryptoKeyPair): Promise<Wallet> {
  const addr = await getAddressFromPublicKey(kp.publicKey);
  return { kp, address: addr, pubkey: new PublicKey(addr) };
}

const toKit = (ix: TransactionInstruction): Instruction => ({
  programAddress: address(ix.programId.toBase58()),
  accounts: ix.keys.map((k) => ({
    address: address(k.pubkey.toBase58()),
    role: k.isSigner
      ? k.isWritable ? AccountRole.WRITABLE_SIGNER : AccountRole.READONLY_SIGNER
      : k.isWritable ? AccountRole.WRITABLE : AccountRole.READONLY,
  })),
  data: ix.data,
});

export function loadProgram(svm: LiteSVM, programId: PublicKey, path: string): void {
  if (!existsSync(path)) {
    throw new Error(`${path} not found: build the program first with  anchor build -- --features localnet`);
  }
  svm.addProgramFromFile(address(programId.toBase58()), path);
}

export function setAccount(svm: LiteSVM, key: PublicKey, owner: PublicKey, data: Uint8Array): void {
  svm.setAccount({
    address: address(key.toBase58()),
    data,
    executable: false,
    lamports: lamports(svm.minimumBalanceForRentExemption(BigInt(data.length)) + 1_000_000n),
    programAddress: address(owner.toBase58()),
    space: BigInt(data.length),
  });
}

export const mintData = (decimals: number): Buffer => {
  const d = Buffer.alloc(82);
  d[44] = decimals;
  d[45] = 1;
  return d;
};

export function tokenAccountData(mint: PublicKey, owner: PublicKey, amount: bigint): Buffer {
  const d = Buffer.alloc(165);
  d.set(mint.toBuffer(), 0);
  d.set(owner.toBuffer(), 32);
  d.writeBigUInt64LE(amount, 64);
  d[108] = 1;
  return d;
}

export const balance = (svm: LiteSVM, token: PublicKey): bigint => {
  const acc = svm.getAccount(address(token.toBase58()));
  return acc.exists ? tokenAmount(Buffer.from(acc.data)) : 0n;
};

export const readAccount = (svm: LiteSVM, key: PublicKey): Buffer => {
  const acc = svm.getAccount(address(key.toBase58()));
  if (!acc.exists) throw new Error(`${key.toBase58()} is not in LiteSVM`);
  return Buffer.from(acc.data);
};

export function setTime(svm: LiteSVM, unixSec: number): void {
  const clock = svm.getClock();
  clock.unixTimestamp = BigInt(unixSec);
  svm.setClock(clock);
}

/** Signs and sends one transaction in LiteSVM; throws with the program logs on failure. */
export async function send(svm: LiteSVM, feePayer: Wallet, ixs: TransactionInstruction[], signers: Wallet[]): Promise<void> {
  svm.expireBlockhash();
  const message = pipe(
    createTransactionMessage({ version: 0 }),
    (m) => setTransactionMessageFeePayer(address(feePayer.address), m),
    (m) => svm.setTransactionMessageLifetimeUsingLatestBlockhash(m),
    (m) => appendTransactionMessageInstructions(ixs.map(toKit), m),
  );
  const tx = await signTransaction(
    [feePayer, ...signers.filter((s) => s !== feePayer)].map((s) => s.kp),
    compileTransaction(message),
  );
  const res = svm.sendTransaction(tx);
  if (res instanceof FailedTransactionMetadata) {
    throw new Error(`${res.err()}\n${res.meta().logs().slice(-6).join('\n')}`);
  }
}

export { TOKEN_PROGRAM_ID };
export const readKeypairBytes = (path: string): Uint8Array => Uint8Array.from(JSON.parse(readFileSync(path, 'utf8')) as number[]);
