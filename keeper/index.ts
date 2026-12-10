import { Connection } from '@solana/web3.js';
import { create, defaultSchedule, nowSec, payoutAll, pick, postPrices, printPairs, tick, type Ctx } from './actions.js';
import { log } from './chain.js';
import { CoinGecko } from './coingecko.js';
import { loadConfig, parseArgs } from './config.js';
import { DEFAULT_CONCURRENT, TICK_SECONDS } from './constants.js';

const USAGE = `Data by CoinGecko API.
usage: tsx keeper/index.ts <command> [flags]
  pick [--pairs N]                       print pairs with the reason for each pick
  create [--lock TS] [--end TS]          pick a pair and create a showdown (TS: unix seconds or ISO time)
                                         (localnet/demo only; on mainnet the Sela worker creates markets at the first entry)
  lock <id> | settle <id> | payout <id>  one action on one showdown
  run [--concurrent N]                   loop: lock, settle, payout, create (default ${DEFAULT_CONCURRENT} showdowns going)
                                         (localnet/demo only; on mainnet the Sela worker creates markets at the first entry)
flags: --dry-run  simulate (sigVerify off) and never send
env: SOLANA_RPC_URL COINGECKO_API_KEY COINGECKO_PLAN KEEPER_KEYPAIR SHOWDOWNS_PROGRAM_ID KEEPER_TICK_SECONDS`;

const ts = (v: string | true | undefined, fallback: number): number => {
  if (typeof v !== 'string') return fallback;
  const n = /^\d+$/.test(v) ? Number(v) : Date.parse(v) / 1000;
  if (!Number.isFinite(n)) throw new Error(`bad time ${v}`);
  return n;
};

async function main() {
  const { positional, flags } = parseArgs(process.argv.slice(2));
  const [command, idArg] = positional;
  if (!command) return console.log(USAGE);
  const cfg = loadConfig();
  const ctx: Ctx = {
    cfg,
    connection: new Connection(cfg.rpcUrl, 'confirmed'),
    cg: new CoinGecko(cfg.coingeckoKey, cfg.plan),
    dryRun: flags['dry-run'] === true,
  };
  const id = () => {
    if (!idArg) throw new Error(`${command} needs a showdown id`);
    return BigInt(idArg);
  };
  switch (command) {
    case 'pick':
      return printPairs(await pick(ctx, Number(flags.pairs ?? 2)));
    case 'create': {
      const [pair] = await pick(ctx, 1);
      if (!pair) throw new Error('no pair found');
      const d = defaultSchedule(nowSec());
      const lockTs = ts(flags.lock, d.lockTs);
      return create(ctx, pair, { lockTs, endTs: ts(flags.end, flags.lock ? lockTs + 24 * 3600 : d.endTs) });
    }
    case 'lock':
    case 'settle':
      return postPrices(ctx, id(), command);
    case 'payout':
      await payoutAll(ctx, id());
      return;
    case 'run': {
      const concurrent = Number(flags.concurrent ?? DEFAULT_CONCURRENT);
      log('run', `start program=${cfg.programId.toBase58()} keeper=${cfg.keeper.publicKey.toBase58()} concurrent=${concurrent} dryRun=${ctx.dryRun}`);
      for (;;) {
        try { await tick(ctx, concurrent); } catch (e) { log('run', `tick FAILED ${(e as Error).message}`); }
        await new Promise((r) => setTimeout(r, TICK_SECONDS * 1000));
      }
    }
    default:
      console.log(USAGE);
  }
}

main().catch((e) => {
  console.error(`error: ${(e as Error).message}`);
  process.exit(1);
});
