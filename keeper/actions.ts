import { Connection, PublicKey } from '@solana/web3.js';
import {
  ata,
  createShowdownIx,
  effectiveStatus,
  entryPda,
  isFinal,
  listEntries,
  lockIx,
  nextShowdownId,
  payoutIx,
  readPumpPoolFor,
  settleIx,
  showdownPda,
  USDC_MINT,
  listShowdowns,
  listAllEntries,
  decodeShowdown,
  type Entry,
  type Showdown,
} from '../sdk/index.js';
import { log, short, submit } from './chain.js';
import type { CoinGecko } from './coingecko.js';
import type { Config } from './config.js';
import { DURATION_HOURS, LOCK_DELAY_HOURS } from './constants.js';
import { describePair, pickPairs, type Pick } from './pick.js';
import { toScaledPrice } from './price.js';

export interface Ctx {
  cfg: Config;
  connection: Connection;
  cg: CoinGecko;
  dryRun: boolean;
}

export const nowSec = () => Math.floor(Date.now() / 1000);

/** Default schedule: lock = next whole hour + LOCK_DELAY_HOURS h, end = lock + DURATION_HOURS h. */
export function defaultSchedule(now: number): { lockTs: number; endTs: number } {
  const lockTs = (Math.floor(now / 3600) + 1 + LOCK_DELAY_HOURS) * 3600;
  return { lockTs, endTs: lockTs + DURATION_HOURS * 3600 };
}

export async function pick(ctx: Ctx, pairs: number, exclude = new Set<string>()): Promise<[Pick, Pick][]> {
  return pickPairs(ctx.cg, {
    pairs,
    exclude,
    log: (l) => log('pick', l),
    checkOnChain: async (pool, token) => {
      const r = await readPumpPoolFor(ctx.connection, new PublicKey(pool), new PublicKey(token));
      return 'error' in r ? r.error : null;
    },
  });
}

export function printPairs(pairs: [Pick, Pick][]): void {
  if (!pairs.length) console.log('no pair found');
  for (const p of pairs) for (const line of describePair(p)) console.log(line);
}

/**
 * Creates a showdown with the max + 1 id from `nextShowdownId`. Do not use once markets can be closed (a closed
 * id must never be re-created); after the lazy-markets upgrade the Sela worker uses `lock_ts * 10 + slot` ids.
 */
export async function create(ctx: Ctx, pair: [Pick, Pick], schedule: { lockTs: number; endTs: number }): Promise<void> {
  const id = await nextShowdownId(ctx.connection, ctx.cfg.programId);
  const [a, b] = pair;
  const ix = createShowdownIx(
    {
      keeper: ctx.cfg.keeper.publicKey,
      id,
      lockTs: schedule.lockTs,
      endTs: schedule.endTs,
      tokenA: new PublicKey(a.token),
      tokenB: new PublicKey(b.token),
      poolA: new PublicKey(a.pool),
      poolB: new PublicKey(b.pool),
    },
    ctx.cfg.programId,
  );
  const res = await submit(ctx.connection, ctx.cfg.keeper, [ix], ctx.dryRun);
  log('create', `id=${id} ${a.name} vs ${b.name} lock=${schedule.lockTs} end=${schedule.endTs} -> ${res}`);
}

async function loadShowdown(ctx: Ctx, id: bigint): Promise<Showdown> {
  const info = await ctx.connection.getAccountInfo(showdownPda(id, ctx.cfg.programId), 'confirmed');
  if (!info) throw new Error(`showdown ${id} does not exist on this cluster`);
  return decodeShowdown(info.data);
}

/** CoinGecko USD prices of both tokens as the program wants them (USD x 1e12) plus the timestamp. */
async function fetchPrices(ctx: Ctx, s: Showdown) {
  const [a, b] = [s.tokenA.toBase58(), s.tokenB.toBase58()];
  const { prices, ts } = await ctx.cg.tokenPrices([a, b]);
  if (!prices[a] || !prices[b]) throw new Error('CoinGecko served no price for one of the tokens');
  return { priceA: toScaledPrice(prices[a]), priceB: toScaledPrice(prices[b]), priceTs: ts };
}

export async function postPrices(ctx: Ctx, id: bigint, kind: 'lock' | 'settle', showdown?: Showdown): Promise<void> {
  const s = showdown ?? (await loadShowdown(ctx, id));
  const prices = await fetchPrices(ctx, s);
  const build = kind === 'lock' ? lockIx : settleIx;
  const ix = build({ keeper: ctx.cfg.keeper.publicKey, showdown: s, ...prices }, ctx.cfg.programId);
  const res = await submit(ctx.connection, ctx.cfg.keeper, [ix], ctx.dryRun);
  log(kind, `id=${id} priceA=${prices.priceA} priceB=${prices.priceB} ts=${prices.priceTs} -> ${res}`);
}

/** Pays every entry of a final showdown, losers too, so each entry's rent returns. */
export async function payoutAll(ctx: Ctx, id: bigint, showdown?: Showdown, entries?: Entry[]): Promise<number> {
  const s = showdown ?? (await loadShowdown(ctx, id));
  const status = effectiveStatus(s, nowSec());
  if (!isFinal(status)) throw new Error(`showdown ${id} is ${status}, not final`);
  const list = entries ?? (await listEntries(ctx.connection, showdownPda(id, ctx.cfg.programId), ctx.cfg.programId)).map((e) => e.entry);
  let paid = 0;
  for (const entry of list) {
    const userUsdc = ata(entry.user, USDC_MINT);
    try {
      const ix = payoutIx({ showdownId: id, entry, userUsdc }, ctx.cfg.programId);
      const res = await submit(ctx.connection, ctx.cfg.keeper, [ix], ctx.dryRun);
      log('payout', `id=${id} user=${short(entry.user)} side=${entry.side} stake=${entry.amount} -> ${res}`);
      paid++;
    } catch (e) {
      log('payout', `id=${id} user=${short(entry.user)} FAILED ${(e as Error).message}`);
    }
  }
  return paid;
}

/** One pass of the `run` loop; all state comes from the chain. */
export async function tick(ctx: Ctx, concurrent: number): Promise<void> {
  const now = nowSec();
  const showdowns = await listShowdowns(ctx.connection, ctx.cfg.programId);
  const finals = showdowns.filter(({ showdown }) => isFinal(effectiveStatus(showdown, now)));
  const guard = async (what: string, f: () => Promise<unknown>) => {
    try { await f(); } catch (e) { log(what, `FAILED ${(e as Error).message}`); }
  };

  for (const { showdown: s } of showdowns) {
    const st = effectiveStatus(s, now);
    if (st === 'Open' && now >= s.lockTs) await guard(`lock id=${s.id}`, () => postPrices(ctx, s.id, 'lock', s));
    if (st === 'Live' && now >= s.endTs) await guard(`settle id=${s.id}`, () => postPrices(ctx, s.id, 'settle', s));
  }

  if (finals.length) {
    const all = await listAllEntries(ctx.connection, ctx.cfg.programId);
    for (const { address, showdown: s } of finals) {
      const entries = all.filter(({ address: ea, entry }) => entryPda(address, entry.user, ctx.cfg.programId).equals(ea)).map((e) => e.entry);
      if (entries.length) await guard(`payout id=${s.id}`, () => payoutAll(ctx, s.id, s, entries));
    }
  }

  const live = showdowns.filter(({ showdown }) => !isFinal(effectiveStatus(showdown, now)));
  if (live.length < concurrent) {
    await guard('create', async () => {
      const taken = new Set(live.flatMap(({ showdown: s }) => [s.tokenA.toBase58(), s.tokenB.toBase58()]));
      const [pair] = await pick(ctx, 1, taken);
      if (!pair) return log('create', 'no pair found this tick');
      await create(ctx, pair, defaultSchedule(now));
    });
  }
}
