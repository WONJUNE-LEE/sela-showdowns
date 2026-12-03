import { DEX, MIN_RESERVE_USD, MIN_VOLUME_24H_USD, MIN_POOL_AGE_DAYS, NETWORK, OHLCV_CANDLES, WSOL } from './constants.js';

/**
 * CoinGecko on-chain API (GeckoTerminal data), the endpoints the keeper uses:
 *  - GET /onchain/pools/megafilter                     candidate pools (PumpSwap, WSOL quote, size/age/volume)
 *  - GET /onchain/networks/solana/tokens/{mint}/pools  a token's pools: is this one its largest?
 *  - GET /onchain/networks/solana/tokens/{mint}/info   mint/freeze authority, holder distribution
 *  - GET /onchain/networks/solana/pools/{pool}/ohlcv/hour  hourly candles for realised volatility
 *  - GET /onchain/simple/networks/solana/token_price/{mints}  the USD prices posted at lock and settle
 */
export class CoinGecko {
  private last = 0;
  private readonly base: string;
  private readonly header: string;
  /** Spacing between requests: demo plan allows 30 calls/min. */
  private readonly gapMs: number;

  constructor(
    private readonly key: string,
    plan: 'pro' | 'demo',
  ) {
    this.base = plan === 'pro' ? 'https://pro-api.coingecko.com/api/v3' : 'https://api.coingecko.com/api/v3';
    this.header = plan === 'pro' ? 'x-cg-pro-api-key' : 'x-cg-demo-api-key';
    this.gapMs = plan === 'pro' ? 100 : 2_100;
  }

  private async get(path: string, query: Record<string, string> = {}): Promise<any> {
    const wait = this.last + this.gapMs - Date.now();
    if (wait > 0) await new Promise((r) => setTimeout(r, wait));
    this.last = Date.now();
    const qs = new URLSearchParams(query).toString();
    const res = await fetch(`${this.base}${path}${qs ? `?${qs}` : ''}`, {
      headers: { accept: 'application/json', [this.header]: this.key },
    });
    if (!res.ok) throw new Error(`CoinGecko ${path} -> HTTP ${res.status}`);
    return res.json();
  }

  /** Pools already narrowed server-side by the pick rules; 20 per page, biggest 24 h volume first. */
  poolsMegafilter(page: number) {
    return this.get('/onchain/pools/megafilter', {
      networks: NETWORK,
      dexes: DEX,
      quote_token_addresses: WSOL,
      reserve_in_usd_min: String(MIN_RESERVE_USD),
      h24_volume_usd_min: String(MIN_VOLUME_24H_USD),
      pool_created_hour_min: String(MIN_POOL_AGE_DAYS * 24),
      sort: 'h24_volume_usd_desc',
      include: 'base_token,quote_token',
      page: String(page),
    });
  }

  tokenPools(mint: string) {
    return this.get(`/onchain/networks/${NETWORK}/tokens/${mint}/pools`, { include: 'quote_token' });
  }

  tokenInfo(mint: string) {
    return this.get(`/onchain/networks/${NETWORK}/tokens/${mint}/info`);
  }

  poolHourlyOhlcv(pool: string) {
    return this.get(`/onchain/networks/${NETWORK}/pools/${pool}/ohlcv/hour`, {
      aggregate: '1',
      limit: String(OHLCV_CANDLES),
      include_empty_intervals: 'true',
    });
  }

  /**
   * USD prices of tokens, by mint. The endpoint gives no price timestamp, so the
   * timestamp is the moment the response arrived.
   */
  async tokenPrices(mints: string[]): Promise<{ prices: Record<string, string>; ts: number }> {
    const json = await this.get(`/onchain/simple/networks/${NETWORK}/token_price/${mints.join(',')}`);
    return { prices: json?.data?.attributes?.token_prices ?? {}, ts: Math.floor(Date.now() / 1000) };
  }
}
