import { readFileSync } from 'node:fs';
import { Keypair, PublicKey } from '@solana/web3.js';
import { PROGRAM_ID } from '../sdk/index.js';

export interface Config {
  rpcUrl: string;
  coingeckoKey: string;
  plan: 'pro' | 'demo';
  keeper: Keypair;
  programId: PublicKey;
}

const need = (name: string): string => {
  const v = process.env[name];
  if (!v) throw new Error(`${name} is not set (see .env.example)`);
  return v;
};

export function loadConfig(): Config {
  const plan = process.env.COINGECKO_PLAN ?? 'pro';
  if (plan !== 'pro' && plan !== 'demo') throw new Error('COINGECKO_PLAN must be "pro" or "demo"');
  const bytes = JSON.parse(readFileSync(need('KEEPER_KEYPAIR'), 'utf8')) as number[];
  return {
    rpcUrl: need('SOLANA_RPC_URL'),
    coingeckoKey: need('COINGECKO_API_KEY'),
    plan,
    keeper: Keypair.fromSecretKey(Uint8Array.from(bytes)),
    programId: process.env.SHOWDOWNS_PROGRAM_ID ? new PublicKey(process.env.SHOWDOWNS_PROGRAM_ID) : PROGRAM_ID,
  };
}

/** Minimal `--flag`, `--flag value` parser. */
export function parseArgs(argv: string[]): { positional: string[]; flags: Record<string, string | true> } {
  const positional: string[] = [];
  const flags: Record<string, string | true> = {};
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i]!;
    if (!a.startsWith('--')) positional.push(a);
    else if (argv[i + 1] !== undefined && !argv[i + 1]!.startsWith('--')) flags[a.slice(2)] = argv[++i]!;
    else flags[a.slice(2)] = true;
  }
  return { positional, flags };
}
