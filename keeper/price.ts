import { PRICE_SCALE } from '../sdk/index.js';

const U64_MAX = (1n << 64n) - 1n;

/**
 * CoinGecko's USD price string ("0.000257805...") to the program's USD x 1e12 as an
 * integer, rounded half up on the 13th decimal. Exact: no floats.
 */
export function toScaledPrice(usd: string): bigint {
  const m = /^(\d+)(?:\.(\d*))?$/.exec(usd.trim());
  if (!m) throw new Error(`not a decimal price: ${JSON.stringify(usd)}`);
  const whole = BigInt(m[1]!);
  const frac = (m[2] ?? '').padEnd(13, '0');
  let scaled = whole * PRICE_SCALE + BigInt(frac.slice(0, 12));
  if (frac.charCodeAt(12) >= 53 /* '5' */) scaled += 1n;
  if (scaled === 0n) throw new Error(`price ${usd} rounds to zero at 1e-12 USD`);
  if (scaled > U64_MAX) throw new Error(`price ${usd} does not fit a u64 at 1e-12 USD`);
  return scaled;
}
