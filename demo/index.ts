// Live replay of one showdown, offline: no wallet, no funds. LiteSVM runs the built program;
// the two PumpSwap pools and the prices are real (mainnet RPC + CoinGecko).
import { existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { address, createKeyPairFromBytes, generateKeyPair, lamports } from '@solana/kit';
import { Connection, PublicKey } from '@solana/web3.js';
import { LiteSVM } from 'litesvm';
import {
  ata,
  createShowdownIx,
  decodeEntry,
  decodeShowdown,
  enterIx,
  entryPda,
  lockIx,
  parsePumpPool,
  payoutIx,
  PROGRAM_ID,
  settleIx,
  showdownPda,
  TOKEN_PROGRAM_ID,
  tokenAmount,
  USDC_MINT,
  vaultPda,
  type PoolReserves,
  type Showdown,
  type Side,
} from '../sdk/index.js';
import { CoinGecko } from '../keeper/coingecko.js';
import { parseArgs } from '../keeper/config.js';
import { pickPairs, describePair, type Pick } from '../keeper/pick.js';
import { toScaledPrice } from '../keeper/price.js';
import { balance, loadProgram, mintData, readAccount, readKeypairBytes, send, setAccount, setTime, tokenAccountData, wallet, type Wallet } from './svm.js';

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const say = (line = '') => console.log(line);
const usdc = (atoms: bigint) => (Number(atoms) / 1e6).toFixed(2);
const pct = (x: number) => `${x >= 0 ? '+' : ''}${(x * 100).toFixed(3)}%`;

async function main() {
  const { flags } = parseArgs(process.argv.slice(2));
  const minutes = Number(flags.minutes ?? 10);
  const simulated = flags['simulated-move'] === undefined ? null : Number(flags['simulated-move']);
  if (simulated !== null && !Number.isFinite(simulated)) throw new Error('--simulated-move needs a percentage, e.g. --simulated-move 3');
  const root = (rel: string) => fileURLToPath(new URL(`../${rel}`, import.meta.url));
  const programPath = typeof flags.program === 'string' ? flags.program : root('demo/program/sela_showdowns.so');
  if (!existsSync(programPath)) throw new Error(`${programPath} not found: rebuild it with  anchor build -- --features localnet  and pass --program target/deploy/sela_showdowns.so`);
  const key = process.env.COINGECKO_API_KEY;
  if (!key) throw new Error('set COINGECKO_API_KEY (a CoinGecko demo or pro key) and, for a pro key, COINGECKO_PLAN=pro');
  const plan = process.env.COINGECKO_PLAN === 'pro' ? 'pro' : 'demo';
  const conn = new Connection(process.env.SOLANA_RPC_URL ?? 'https://api.mainnet-beta.solana.com', 'confirmed');
  const cg = new CoinGecko(key, plan);

  say('Sela Showdowns: live replay. Data by CoinGecko API (CoinGecko on-chain prices and pool data).');
  say(`No wallet, no funds: the program runs in-process (LiteSVM); pools and prices are real mainnet data.`);
  say();

  // 1. Choose two real tokens with the keeper's rules.
  say('Step 1: picking a pair from CoinGecko on-chain data (reasons below)...');
  const [pair] = await pickPairs(cg, {
    pairs: 1,
    log: (l) => say(`  ${l}`),
    checkOnChain: async (pool, token) => {
      const info = await conn.getAccountInfo(new PublicKey(pool));
      if (!info) return 'pool account missing';
      const p = parsePumpPool(info.owner, info.data);
      return 'error' in p ? p.error : p.baseMint.toBase58() === token ? null : 'base mint differs';
    },
  });
  if (!pair) throw new Error('CoinGecko served no valid pair right now; try again in a few minutes');
  for (const line of describePair(pair)) say(line);
  const [a, b]: [Pick, Pick] = pair;
  const tokens = [new PublicKey(a.token), new PublicKey(b.token)] as const;
  const pools = [new PublicKey(a.pool), new PublicKey(b.pool)] as const;

  // 2. The program, the keeper, USDC and three funded test wallets, all inside LiteSVM.
  const svm = new LiteSVM();
  loadProgram(svm, PROGRAM_ID, programPath);
  const keeper = await wallet(await createKeyPairFromBytes(readKeypairBytes(root('programs/sela-showdowns/tests/keys/test-only-keeper.json'))));
  svm.airdrop(address(keeper.address), lamports(10_000_000_000n));
  setAccount(svm, USDC_MINT, TOKEN_PROGRAM_ID, mintData(6));
  const stakes: [string, Side, bigint][] = [['Alice', 'A', 5_000_000n], ['Bob', 'B', 3_000_000n], ['Carol', 'B', 2_000_000n]];
  const people = await Promise.all(
    stakes.map(async ([name, side, amount]) => {
      const w = await wallet(await generateKeyPair());
      const token = ata(w.pubkey, USDC_MINT);
      setAccount(svm, token, TOKEN_PROGRAM_ID, tokenAccountData(USDC_MINT, w.pubkey, amount));
      return { name, side, amount, w, token };
    }),
  );

  // Real pools and vaults: one getMultipleAccounts (one slot), copied into LiteSVM.
  const poolInfo = await conn.getMultipleAccountsInfo([...pools]);
  const parsed = poolInfo.map((i) => parsePumpPool(i!.owner, i!.data));
  const vaults = parsed.flatMap((p) => ('error' in p ? [] : [p.baseVault, p.quoteVault]));
  async function snapshot() {
    const keys = [...pools, ...vaults];
    const infos = await conn.getMultipleAccountsInfo(keys);
    keys.forEach((k, i) => setAccount(svm, k, infos[i]!.owner, infos[i]!.data));
    const px = await cg.tokenPrices(tokens.map((t) => t.toBase58()));
    const price = (t: PublicKey) => {
      const v = px.prices[t.toBase58()];
      if (!v) throw new Error('CoinGecko served no price');
      return toScaledPrice(v);
    };
    return { priceA: price(tokens[0]), priceB: price(tokens[1]), priceTs: px.ts };
  }

  // 3. Create, enter.
  say();
  say('Step 2: the keeper creates the showdown; three test wallets enter.');
  await snapshot();
  const now = Math.floor(Date.now() / 1000);
  const id = 0n;
  const lockTs = now + 30;
  const endTs = lockTs + Math.round(minutes * 60);
  setTime(svm, now);
  await send(svm, keeper, [createShowdownIx({ keeper: keeper.pubkey, id, lockTs, endTs, tokenA: tokens[0], tokenB: tokens[1], poolA: pools[0], poolB: pools[1] })], [keeper]);
  for (const p of people) {
    await send(svm, keeper, [enterIx({ user: p.w.pubkey, payer: keeper.pubkey, showdownId: id, side: p.side, amount: p.amount, userUsdc: p.token })], [keeper, p.w]);
    say(`  ${p.name} stakes ${usdc(p.amount)} USDC on ${p.side === 'A' ? a.name : b.name}`);
  }

  // 4. Lock with the real start data.
  say();
  say('Step 3: lock with real start data (CoinGecko prices + pool reserves at this moment).');
  setTime(svm, lockTs);
  const start = await snapshot();
  const showdown = showdownPda(id);
  await send(svm, keeper, [lockIx({ keeper: keeper.pubkey, showdown: decodeShowdown(readAccount(svm, showdown)), ...start })], [keeper]);
  const locked = decodeShowdown(readAccount(svm, showdown));
  say(`  status ${locked.status}${locked.voidReason ? ` (${locked.voidReason})` : ''}; start prices USD ${Number(locked.startPriceA) / 1e12} and ${Number(locked.startPriceB) / 1e12}`);

  let end: { priceA: bigint; priceB: bigint; priceTs: number };
  if (simulated === null) {
    // 5. Wait in real time, then settle with the real end data.
    const waitUntil = Date.now() + minutes * 60_000;
    say();
    say(`Step 4: waiting ${minutes} minute(s) of real time for the real prices and pools to move...`);
    while (Date.now() < waitUntil) {
      await sleep(Math.min(30_000, waitUntil - Date.now()));
      say(`  ${Math.max(0, Math.ceil((waitUntil - Date.now()) / 1000))} s left`);
    }
    say();
    say('Step 5: settle with real end data, then pay out every entry.');
    setTime(svm, Math.max(endTs, Math.floor(Date.now() / 1000)));
    end = await snapshot();
  } else {
    // SIMULATED: the same declared move on token A's CoinGecko price and pool; token B unchanged.
    const bps = BigInt(Math.round(simulated * 100));
    say();
    say(`Step 4: SIMULATED MOVE (not market data): token A (${a.name}) ${simulated >= 0 ? '+' : ''}${simulated}% on both its CoinGecko price and its pool's effective reserves; token B unchanged. No waiting.`);
    const pa = parsed[0]!;
    if ('error' in pa) throw new Error(pa.error);
    const vaultData = readAccount(svm, pa.quoteVault);
    const effective = tokenAmount(vaultData) + pa.virtualQuoteReserves;
    vaultData.writeBigUInt64LE(((effective * (10_000n + bps)) / 10_000n) - pa.virtualQuoteReserves, 64);
    setAccount(svm, pa.quoteVault, new PublicKey((svm.getAccount(address(pa.quoteVault.toBase58())) as { programAddress: string }).programAddress), vaultData);
    setTime(svm, endTs);
    end = { priceA: (start.priceA * (10_000n + bps)) / 10_000n, priceB: start.priceB, priceTs: endTs };
    say();
    say('Step 5: settle with the simulated end data, then pay out every entry.');
  }
  await send(svm, keeper, [settleIx({ keeper: keeper.pubkey, showdown: decodeShowdown(readAccount(svm, showdown)), ...end })], [keeper]);
  const s: Showdown = decodeShowdown(readAccount(svm, showdown));
  const entries = people.map((p) => ({ p, entry: decodeEntry(readAccount(svm, entryPda(showdown, p.w.pubkey))) }));
  for (const { p, entry } of entries) {
    await send(svm, keeper, [payoutIx({ showdownId: id, entry, userUsdc: p.token })], [keeper]);
  }

  // 7. Result.
  const cgGrowth = (st: bigint, en: bigint) => Number(en) / Number(st) - 1;
  const poolGrowth = (st: PoolReserves, en: PoolReserves) => (Number(en.quote) / Number(en.base)) / (Number(st.quote) / Number(st.base)) - 1;
  say();
  say(simulated === null ? '=== Result (Data by CoinGecko API, real market data) ===' : `=== Result: SIMULATED MOVE (not market data): start data is real (Data by CoinGecko API), the end data is token A ${simulated}% and token B unchanged ===`);
  const outcome =
    s.status === 'SettledA' ? `winner: ${a.name} (side A)` : s.status === 'SettledB' ? `winner: ${b.name} (side B)` : `VOID (${s.voidReason}): everyone is refunded`;
  say(outcome);
  say('growth over the window          CoinGecko price (USD)   PumpSwap pool (SOL)');
  say(`  ${a.name.padEnd(24)} ${pct(cgGrowth(s.startPriceA, s.endPriceA)).padStart(14)} ${pct(poolGrowth(s.startPoolA, s.endPoolA)).padStart(16)}`);
  say(`  ${b.name.padEnd(24)} ${pct(cgGrowth(s.startPriceB, s.endPriceB)).padStart(14)} ${pct(poolGrowth(s.startPoolB, s.endPoolB)).padStart(16)}`);
  if (s.status === 'Void' && s.voidReason === 'Disagree') say('  CoinGecko and the on-chain pools disagree on the winner, so everyone is refunded — the guard working.');
  say('payouts (USDC):');
  for (const { p } of entries) {
    const got = balance(svm, p.token);
    say(`  ${p.name.padEnd(6)} staked ${usdc(p.amount)} on ${p.side} -> paid ${usdc(got)}  (net ${usdc(got) === usdc(p.amount) ? '0.00' : (Number(got - p.amount) / 1e6).toFixed(2)})`);
  }
  say(`vault left: ${usdc(balance(svm, vaultPda(showdown)))} USDC (rounding dust)`);
}

main().catch((e) => {
  console.error(process.env.DEBUG ? e : `error: ${(e as Error).message}`);
  process.exit(1);
});
