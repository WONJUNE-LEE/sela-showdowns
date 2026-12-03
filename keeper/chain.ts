import {
  Connection,
  Keypair,
  type PublicKey,
  type TransactionInstruction,
  TransactionMessage,
  VersionedTransaction,
} from '@solana/web3.js';

export const log = (action: string, detail: string): void => {
  console.log(`${new Date().toISOString()} ${action} ${detail}`);
};

/**
 * Sends `ixs` with `keeper` as fee payer and signer, or with `dryRun` only simulates
 * (sigVerify off, never sent). Returns the signature or "dry-run ok"; throws on failure.
 */
export async function submit(
  connection: Connection,
  keeper: Keypair,
  ixs: TransactionInstruction[],
  dryRun: boolean,
  extraSigners: Keypair[] = [],
): Promise<string> {
  const { blockhash, lastValidBlockHeight } = await connection.getLatestBlockhash('confirmed');
  const message = new TransactionMessage({ payerKey: keeper.publicKey, recentBlockhash: blockhash, instructions: ixs }).compileToV0Message();
  const tx = new VersionedTransaction(message);
  if (dryRun) {
    const sim = await connection.simulateTransaction(tx, { sigVerify: false, commitment: 'confirmed' });
    if (sim.value.err) {
      const tail = (sim.value.logs ?? []).slice(-4).join(' | ');
      throw new Error(`simulation failed: ${JSON.stringify(sim.value.err)}${tail ? ` [${tail}]` : ''}`);
    }
    return `dry-run ok (${sim.value.unitsConsumed ?? '?'} CU)`;
  }
  tx.sign([keeper, ...extraSigners]);
  const signature = await connection.sendTransaction(tx, { skipPreflight: false });
  await connection.confirmTransaction({ signature, blockhash, lastValidBlockHeight }, 'confirmed');
  return signature;
}

export const short = (k: PublicKey | string): string => k.toString().slice(0, 4) + '..' + k.toString().slice(-4);
