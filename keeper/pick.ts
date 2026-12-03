import {
  DEX,
  MAX_CANDIDATE_PAGES,
  MAX_TOP10_HOLDER_PERCENT,
  MAX_VOLATILITY_RATIO,
  MIN_OHLCV_CANDLES,
  MIN_POOL_AGE_DAYS,
  MIN_RESERVE_USD,
  MIN_VOLUME_24H_USD,
  WSOL,
} from './constants.js';
import type { CoinGecko } from './coingecko.js';

export interface Candidate {
  pool: string;
  token: string;
  name: string;
  reserveUsd: number;
  volume24hUsd: number;
  createdAt: string;
  dex: string;
  quote: string;
}

export interface Pick extends Candidate {
  top10Percent: number | null;
  /** Standard deviation of hourly log returns of the close, over 7 days. */
  volatility: number;
  reasons: string[];
}

const idOf = (rel: any): string => String(rel?.data?.id ?? '').replace(/^solana_/, '');
const usd = (n: number) => `$${Math.round(n).toLocaleString('en-US')}`;

/** Pool rows from a megafilter / token-pools response. */
export function parsePools(json: any): Candidate[] {
  return (json?.data ?? []).map((p: any) => ({
    pool: p.attributes.address,
    token: idOf(p.relationships?.base_token),
    name: p.attributes.name,
    reserveUsd: Number(p.attributes.reserve_in_usd),
    volume24hUsd: Number(p.attributes.volume_usd?.h24),
    createdAt: p.attributes.pool_created_at,
    dex: p.relationships?.dex?.data?.id,
    quote: idOf(p.relationships?.quote_token),
  }));
}

/** Rules on the pool row itself. Returns the reasons it fails (empty = passes). */
export function poolFailures(c: Candidate, nowSec: number): string[] {
  const out: string[] = [];
  if (c.dex !== DEX) out.push(`dex is ${c.dex}, not PumpSwap`);
  if (c.quote !== WSOL) out.push('not quoted in WSOL');
  if (!(c.reserveUsd >= MIN_RESERVE_USD)) out.push(`reserve ${usd(c.reserveUsd)} < ${usd(MIN_RESERVE_USD)}`);
  if (!(c.volume24hUsd >= MIN_VOLUME_24H_USD)) out.push(`24h volume ${usd(c.volume24hUsd)} < ${usd(MIN_VOLUME_24H_USD)}`);
  const ageDays = (nowSec - Date.parse(c.createdAt) / 1000) / 86_400;
  if (!(ageDays >= MIN_POOL_AGE_DAYS)) out.push(`pool age ${Number.isFinite(ageDays) ? ageDays.toFixed(1) : '?'} d < ${MIN_POOL_AGE_DAYS} d`);
  return out;
}

/** The candidate's pool must be the token's largest pool (by reserve) among the token's pools. */
export function largestPoolFailure(c: Candidate, tokenPoolsJson: any): string | null {
  const pools = parsePools(tokenPoolsJson).filter((p) => Number.isFinite(p.reserveUsd));
  if (!pools.length) return 'no pools served for the token';
  const biggest = pools.reduce((a, b) => (b.reserveUsd > a.reserveUsd ? b : a));
  return biggest.pool === c.pool ? null : `largest pool is ${biggest.dex} ${biggest.pool} (${usd(biggest.reserveUsd)}), not this one`;
}

/** Token info: no mint or freeze authority (missing data fails); top-10 share checked if served. */
export function tokenInfoCheck(infoJson: any): { failure: string | null; top10Percent: number | null } {
  const a = infoJson?.data?.attributes;
  if (!a) return { failure: 'no token info served', top10Percent: null };
  if (a.mint_authority !== 'no') return { failure: `mint authority: ${a.mint_authority ?? 'missing'}`, top10Percent: null };
  if (a.freeze_authority !== 'no') return { failure: `freeze authority: ${a.freeze_authority ?? 'missing'}`, top10Percent: null };
  const raw = a.holders?.distribution_percentage?.top_10;
  const top10 = raw === undefined || raw === null ? null : Number(raw);
  if (top10 !== null && !(top10 <= MAX_TOP10_HOLDER_PERCENT)) {
    return { failure: `top-10 holders own ${top10}% > ${MAX_TOP10_HOLDER_PERCENT}%`, top10Percent: top10 };
  }
  return { failure: null, top10Percent: top10 };
}

/** Realised volatility: stdev of log returns between consecutive hourly closes; null if too few candles. */
export function realisedVolatility(ohlcvJson: any): number | null {
  const list: number[][] = ohlcvJson?.data?.attributes?.ohlcv_list ?? [];
  const closes = [...list].sort((x, y) => x[0]! - y[0]!).map((c) => Number(c[4]));
  if (list.length < MIN_OHLCV_CANDLES || closes.some((x) => !(x > 0))) return null;
  const returns = closes.slice(1).map((c, i) => Math.log(c / closes[i]!));
  const mean = returns.reduce((s, x) => s + x, 0) / returns.length;
  return Math.sqrt(returns.reduce((s, x) => s + (x - mean) ** 2, 0) / (returns.length - 1));
}

/**
 * Greedy pairing by volatility: walking from the calmest token up, each token takes the
 * next unpaired token whose volatility is at most MAX_VOLATILITY_RATIO times its own.
 */
export function pairUp<T extends { volatility: number }>(picks: T[]): [T, T][] {
  const sorted = [...picks].sort((a, b) => a.volatility - b.volatility);
  const used = new Set<number>();
  const pairs: [T, T][] = [];
  sorted.forEach((a, i) => {
    if (used.has(i)) return;
    const j = sorted.findIndex((b, k) => k > i && !used.has(k) && b.volatility <= a.volatility * MAX_VOLATILITY_RATIO);
    if (j >= 0) {
      used.add(i).add(j);
      pairs.push([a, sorted[j]!]);
    }
  });
  return pairs;
}

export interface PickOptions {
  pairs: number;
  /** Tokens to skip (already in a showdown). */
  exclude?: Set<string>;
  /** On-chain check of the pool as the program will see it; returns a failure or null. */
  checkOnChain: (pool: string, token: string) => Promise<string | null>;
  log: (line: string) => void;
  nowSec?: number;
}

/** Scans CoinGecko candidates in volume order until `pairs` pairs are found or candidates run out. */
export async function pickPairs(cg: CoinGecko, o: PickOptions): Promise<[Pick, Pick][]> {
  const now = o.nowSec ?? Math.floor(Date.now() / 1000);
  const accepted: Pick[] = [];
  const seen = new Set<string>(o.exclude);
  let pairs: [Pick, Pick][] = [];
  for (let page = 1; page <= MAX_CANDIDATE_PAGES && pairs.length < o.pairs; page++) {
    for (const c of parsePools(await cg.poolsMegafilter(page))) {
      if (pairs.length >= o.pairs) break;
      if (seen.has(c.token)) continue;
      seen.add(c.token);
      const reject = (why: string) => o.log(`skip ${c.name} ${c.token}: ${why}`);
      const bad = poolFailures(c, now)[0];
      if (bad) { reject(bad); continue; }
      const largest = largestPoolFailure(c, await cg.tokenPools(c.token));
      if (largest) { reject(largest); continue; }
      const info = tokenInfoCheck(await cg.tokenInfo(c.token));
      if (info.failure) { reject(info.failure); continue; }
      const chain = await o.checkOnChain(c.pool, c.token);
      if (chain) { reject(`on-chain pool check: ${chain}`); continue; }
      const volatility = realisedVolatility(await cg.poolHourlyOhlcv(c.pool));
      if (volatility === null) { reject('too few hourly candles for a 7-day volatility'); continue; }
      const ageDays = (now - Date.parse(c.createdAt) / 1000) / 86_400;
      accepted.push({
        ...c,
        top10Percent: info.top10Percent,
        volatility,
        reasons: [
          `largest pool is PumpSwap/WSOL, reserve ${usd(c.reserveUsd)} (>= ${usd(MIN_RESERVE_USD)})`,
          `pool age ${ageDays.toFixed(0)} d (>= ${MIN_POOL_AGE_DAYS} d), 24h volume ${usd(c.volume24hUsd)} (>= ${usd(MIN_VOLUME_24H_USD)})`,
          `no mint authority, no freeze authority`,
          info.top10Percent === null ? 'holder distribution not served (not checked)' : `top-10 holders own ${info.top10Percent}% (<= ${MAX_TOP10_HOLDER_PERCENT}%)`,
          `7-day realised volatility ${(volatility * 100).toFixed(2)}% per hour`,
        ],
      });
      o.log(`accept ${c.name} ${c.token} (vol ${(volatility * 100).toFixed(2)}%/h)`);
      pairs = pairUp(accepted);
    }
  }
  return pairs.slice(0, o.pairs);
}

export function describePair([a, b]: [Pick, Pick]): string[] {
  const ratio = Math.max(a.volatility, b.volatility) / Math.min(a.volatility, b.volatility);
  const lines = [`PAIR ${a.name} vs ${b.name}: volatilities ${(a.volatility * 100).toFixed(2)}% and ${(b.volatility * 100).toFixed(2)}% per hour, ratio ${ratio.toFixed(2)} (<= ${MAX_VOLATILITY_RATIO})`];
  for (const p of [a, b]) {
    lines.push(`  ${p.name}  token ${p.token}  pool ${p.pool}`);
    for (const r of p.reasons) lines.push(`    - ${r}`);
  }
  return lines;
}
