import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { largestPoolFailure, pairUp, parsePools, poolFailures, realisedVolatility, tokenInfoCheck } from './pick.js';

const fixture = (name: string) => JSON.parse(readFileSync(new URL(`./fixtures/${name}`, import.meta.url), 'utf8'));
// Fixtures are live CoinGecko responses recorded on 2026-12-03.
const NOW = Date.parse('2026-12-03T04:17:00Z') / 1000;

test('megafilter pools parse and pass the pool rules', () => {
  const pools = parsePools(fixture('megafilter.json'));
  assert.equal(pools[0]!.name, 'CLAUDIA / SOL');
  assert.equal(pools[0]!.token, '2j5SaS7xy776qCBpyPQbZjyQSAtKiFgrwjfErthnW2ZM');
  assert.deepEqual(poolFailures(pools[0]!, NOW), []);
});

test('pool rules reject small, young, quiet, wrong-dex and wrong-quote pools', () => {
  const base = parsePools(fixture('megafilter.json'))[0]!;
  assert.match(poolFailures({ ...base, reserveUsd: 99_999 }, NOW)[0]!, /reserve/);
  assert.match(poolFailures({ ...base, volume24hUsd: 49_999 }, NOW)[0]!, /24h volume/);
  assert.match(poolFailures({ ...base, createdAt: '2026-11-30T00:00:00Z' }, NOW)[0]!, /pool age/);
  assert.match(poolFailures({ ...base, dex: 'raydium' }, NOW)[0]!, /PumpSwap/);
  assert.match(poolFailures({ ...base, quote: 'EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v' }, NOW)[0]!, /WSOL/);
});

test('a token whose largest pool is elsewhere is rejected', () => {
  const usdcPumpPool = parsePools(fixture('megafilter.json')).find((p) => p.name === 'USDC / SOL')!;
  assert.match(largestPoolFailure(usdcPumpPool, fixture('token-pools-usdc.json'))!, /largest pool is/);
  const own = parsePools(fixture('token-pools-usdc.json'));
  const biggest = own.reduce((a, b) => (b.reserveUsd > a.reserveUsd ? b : a));
  assert.equal(largestPoolFailure(biggest, fixture('token-pools-usdc.json')), null);
});

test('token info: clean passes, authorities and concentration fail, missing data fails', () => {
  assert.deepEqual(tokenInfoCheck(fixture('info-clean.json')), { failure: null, top10Percent: 20.4366 });
  assert.match(tokenInfoCheck(fixture('info-usdc.json')).failure!, /mint authority/);
  assert.match(tokenInfoCheck(fixture('info-concentrated.json')).failure!, /top-10 holders own 59/);
  assert.match(tokenInfoCheck({}).failure!, /no token info/);
  const noHolders = { data: { attributes: { mint_authority: 'no', freeze_authority: 'no' } } };
  assert.deepEqual(tokenInfoCheck(noHolders), { failure: null, top10Percent: null });
  assert.match(tokenInfoCheck({ data: { attributes: { mint_authority: 'no' } } }).failure!, /freeze authority/);
});

test('realised volatility from 7 days of hourly candles', () => {
  const vol = realisedVolatility(fixture('ohlcv-hour.json'))!;
  assert.ok(vol > 0.06 && vol < 0.08, `got ${vol}`);
  const flat = { data: { attributes: { ohlcv_list: Array.from({ length: 168 }, (_, i) => [i * 3600, 1, 1, 1, 1, 0]) } } };
  assert.equal(realisedVolatility(flat), 0);
  assert.equal(realisedVolatility({ data: { attributes: { ohlcv_list: [[0, 1, 1, 1, 1, 0]] } } }), null);
});

test('pairs need volatilities within 30% and use each token once', () => {
  const t = (name: string, volatility: number) => ({ name, volatility });
  const pairs = pairUp([t('a', 0.07), t('b', 0.02), t('c', 0.0215), t('d', 0.09), t('e', 0.0725), t('f', 0.5)]);
  assert.deepEqual(pairs.map(([x, y]) => [x.name, y.name]), [['b', 'c'], ['a', 'e']]);
  assert.deepEqual(pairUp([t('x', 0.01), t('y', 0.0131)]), []);
  assert.equal(pairUp([t('x', 0.01), t('y', 0.013)]).length, 1);
});
