# Sela Showdowns

User-vs-user USDC pools on "token A vs token B: which rises more in 24 hours", on Solana, with CoinGecko data.

In Sela (a consumer trading app on Solana, pre-launch, closed source) a user opens the Showdowns tab, picks a side of a pair, and stakes $1 to $10 USDC. When the 24 hours end, the result is settled on-chain and the winners are paid out automatically. If the showdown is void, every stake is refunded.

This repo holds the new feature's own parts: the on-chain program, the TypeScript client (SDK), the keeper service, and a demo a judge can run. The Sela app itself is private and is shown in the [demo video](https://youtu.be/Z5NwMC2NHI8).

## How it works

1. **Create.** The keeper picks two tokens, each with its PumpSwap pool (quoted in WSOL), and sets a lock time and an end time. The showdown is created at its first entry: `create_showdown` runs in the same transaction as the first `enter`, co-signed by the keeper. A second create with the same values does nothing. A create with different values fails (`OfferMismatch`).
2. **Enter.** Before the lock time, a user stakes 1 to 10 USDC on side A or B. One entry per user per showdown, one side. Stakes go to a USDC vault owned by the showdown account (`enter`). A showdown holds at most 500 USDC in total.
3. **Lock.** After the lock time the keeper posts the two CoinGecko USD prices. The program also reads both PumpSwap pools on-chain and stores their reserves (`lock`). If one side has no entries, the showdown is void (one-sided).
4. **Settle.** After the end time the keeper posts the end prices, and the program reads the pools again (`settle`). The winner by CoinGecko is the token with the larger price ratio (end ÷ start). The winner by the pools is the token with the larger pool price ratio. If the two winners differ, the showdown is void. If both tokens moved by exactly the same ratio on CoinGecko, it is void (tie). Otherwise the showdown is settled for that side.
5. **Payout.** Anyone can send `payout` for an entry. A void showdown refunds the stake. On a settled showdown, a winner gets `stake + floor(stake × losing total ÷ winning total)`, and a loser gets nothing. There are no fees. The entry account is closed and its rent goes back to whoever paid it. The keeper pays out every entry.
6. **Close.** A day after the end, the keeper closes the finished showdown (`close_showdown`). This works only when the vault holds less than 1,000 base units (0.001 USDC), which is rounding dust. The dust goes to the keeper's USDC account. The rent of the showdown account and the vault goes back to the keeper.

Timeouts (the program derives them from the clock, no transaction needed): an Open showdown more than 1 hour past its lock time, or a Live showdown more than 24 hours past its end time, counts as void. Anyone can then send the refund payouts.

Price posts must be at most 300 seconds old against the chain clock and must be non-zero.

### Trust model

- The keeper key (`HJE1QkAjHY8HWisSiQzC6eq4C5iHVA6xBHMcVZuBE8jz`) is the only key that can create showdowns, post prices and close showdowns. It is compiled into the program. It cannot pick a winner the chain disagrees with: the program settles for a side only when the CoinGecko prices and the on-chain PumpSwap pool reserves agree on it. Otherwise the showdown is void and everyone is refunded.
- The keeper can still choose which pairs to create and when to post prices, within the lock and settle windows.
- The program is upgradeable. The Sela team keeps the upgrade authority (`BkEKwoC4oQToYdX8ZkTmnvBGXGCwFynCvUYmzJfX4c5m`, see `deploy/mainnet/README.md`). An upgrade could change these rules. The program was upgraded on 2026-12-10: `create_showdown` became idempotent (a market is created at its first entry, co-signed by the keeper) and `close_showdown` was added. Account layouts did not change.
- The keeper can close a finished showdown only when its vault holds less than 0.001 USDC (1,000 base units), which is rounding dust. The dust goes to the keeper. The keeper cannot move a stake: while the vault holds 1,000 base units or more, the close fails. The keeper pays the rent of the showdown and vault accounts at creation and gets it back at close.

### Numbers and risk

A showdown is a small relative-value position: "A outperforms B over 24 hours", with the stake as the most you can lose.

- **Integer money math.** Amounts are USDC base units (6 decimals). A winner gets `stake + floor(stake × losing total ÷ winning total)`, computed in 128-bit integers. The rounding dust (less than one base unit per winning entry) stays in the vault. A void refunds the exact stake.
- **Close rule.** `close_showdown` needs a final showdown (settled or void) and a vault with less than 1,000 base units. Only the keeper can send it. One known limit: anyone can send 1,000 base units or more to a vault, and that blocks the close of that showdown. No stake moves; the showdown stays open and its accounts keep their rent.
- **Limits** (program constants): 1 to 10 USDC per user per showdown, 500 USDC per showdown in total.
- **Two sources must agree.** CoinGecko's prices pick the winner. The program reads both PumpSwap pools itself at lock and at settle and compares pool growth with exact 256-bit cross-multiplication. If the two disagree, if CoinGecko shows a tie, or if one side has no entries, the showdown is void and everyone is refunded. On 2026-12-03 we measured CoinGecko prices against each token's top pool for 30 tokens: the gap was a median 51 bps for long-tail tokens and up to about 300 bps. So a very close race is expected to void rather than pay out on a winner the two sources dispute.
- **Stale data voids; it is never guessed.** Price posts more than 300 seconds old against the chain clock, or zero, are refused. A showdown not locked within 1 hour of its lock time, or not settled within 24 hours of its end time, counts as void, and anyone can send the refunds.
- **What remains.** The keeper chooses the pairs and when to post prices within the windows. The program is upgradeable (see Trust model). A large trade at the moment of a read can move a pool; the caps keep the pot small. The "if you win" amount shown before entering is an estimate: the final payout depends on how much the other side holds at lock.

## How CoinGecko API is used

The keeper calls the CoinGecko on-chain API (GeckoTerminal data) from `keeper/coingecko.ts`. Pair selection is in `keeper/pick.ts`, and its limits are in `keeper/constants.ts`.

| Endpoint | Used for |
| --- | --- |
| `GET /onchain/pools/megafilter` | Candidate pools: Solana, PumpSwap, WSOL quote, reserve at least $100,000, 24 h volume at least $50,000, pool at least 7 days old, sorted by 24 h volume (3 pages of 20 per pick). |
| `GET /onchain/networks/solana/tokens/{mint}/pools` | Checks that the candidate pool is the token's largest pool by reserve. |
| `GET /onchain/networks/solana/tokens/{mint}/info` | Rejects tokens with a mint or freeze authority. Rejects tokens whose top-10 holders own more than 40% (checked only when CoinGecko serves holders). |
| `GET /onchain/networks/solana/pools/{pool}/ohlcv/hour` | 168 hourly candles (7 days) to compute realised volatility (standard deviation of hourly log returns). At least 160 candles are needed. |
| `GET /onchain/simple/networks/solana/token_price/{mints}` | The USD prices the keeper posts on-chain at lock and at settle. |

Pair rules: two tokens are paired when the larger volatility is at most 1.3 times the smaller. This keeps the two sides of a showdown comparable. Each pick prints the reason for every accepted token (`pnpm keeper pick`).

Settlement prices are the `token_price` values. That endpoint gives no price timestamp, so the keeper uses the time the response arrived. The program checks that time against the chain clock (at most 300 seconds apart).

In the Sela app, the live percentage and the race chart of a showdown use CoinGecko-backed market data. That code is private. The screenshots below are from the app on Solana mainnet during the 2026-12-09 smoke.

## How Solana is used

- **Anchor program** (`programs/sela-showdowns`, Anchor 1.2.2). Accounts: `Showdown` (tokens, pools, vaults, times, totals, start and end prices and reserves, status, void reason) and `Entry` (user, side, amount, who paid the rent). Six instructions: `create_showdown`, `enter`, `lock`, `settle`, `payout`, `close_showdown`. Events are emitted at each step.
- **USDC vault.** Each showdown owns an associated token account for USDC (the mainnet USDC mint, classic SPL Token). Only the program can move funds out of it: stakes through `payout`, and rounding dust under 0.001 USDC through `close_showdown`.
- **PumpSwap pool reads** (`src/pump.rs`). The program reads the pool account and the two token vaults and uses effective reserves, as the pump-fun docs describe (`pump-fun/pump-public-docs`, `docs/PUMP_SWAP_README.md`, "Quoting: effective quote reserves", and `docs/VIRTUAL_QUOTE_RESERVES_FEE_ADJUSTMENT.md`): `effective_quote_reserves = quote vault amount + virtual_quote_reserves`. The base side is the raw base vault amount. Pool growth is compared with exact 256-bit integer cross-multiplication, no floats.
- **Sponsored transactions in the Sela app.** The user signs. Sela pays the network fee and the rent of the `Entry` account (`enter` has a separate `payer` signer). The rent is returned to that payer when the entry is paid out and closed. The first entry of a showdown also carries `create_showdown`, co-signed by the keeper, who pays the rent of the showdown and vault accounts.

## Mainnet

- Program id: `7UMbXnCUJGY3chDe9uxEi6AorFcA4R39rbhoaaX7VbeL`
- Keeper: `HJE1QkAjHY8HWisSiQzC6eq4C5iHVA6xBHMcVZuBE8jz`
- Upgrade authority: `BkEKwoC4oQToYdX8ZkTmnvBGXGCwFynCvUYmzJfX4c5m`
- Build: `anchor build -- --features mainnet` (Anchor 1.2.2, Solana CLI 4.1.2). `deploy/mainnet/sela_showdowns.so` (the mainnet-next build) has sha256 `4b04e294ce1d608630fd7c5f9d2580029a985afd820036021d33a37d7b384772` and is 266,680 bytes.
- Upgraded on 2026-12-10: slot 479642104, transaction `3KLWx1Riq2Hw6r58ZgRGBWCKsg39nH3r9J3mWbK5CrVy4AhjjyYs4bdkSbZRCrcVzZfg6v4ir4CLn9yuZq94ojD9`; a `solana program dump` matches the sha256 above byte for byte (sha256 over the program length)
- First market created by its first entry on 2026-12-10 (showdown 17968788000): transaction `3BKSZRWX825y2MwNSrBK2VMXz8JXUD1MDDvMRQmGmBwPZgRb7dfcGZh4Kexe9ijTTPaEd4NEJ7cMAgvDqTyTXVQN` holds `create_showdown` and `enter` (signers: Sela's fee payer, the keeper, the user; $2 on side A). A second user then entered side B with a plain `enter`: `3Ljodbixm7moeoj1BmtufHceoLL99gSwLV1buAqmHcha76iGcz7miSc2Qbuy6ruVfHA7cvxn1S9k6Yt8K9Z3H6xx` ($1)
- The same showdown then ran its full cycle on mainnet: `lock` on 2026-12-10 at 05:00:05 UTC (`56A6yJoGbZjWB1dDfXGdL8x2L1CKYA1YTpRFEyb52A7Sfr4DzQngh3mewv35N1ney4ehvQm7o5Sf4v4YQeKNG3cm`), `settle` on 2026-12-11 at 05:00:07 UTC (`2vWw1P9UESfCFVZkkzAgQqTbgMQxbLavi9DL57jvCamehS4zYEieiwTcP7ZpMwrwQmAAH7kcLsUAUZv9CdhTDWz5`: on CoinGecko side A fell 6.53% and side B 8.67%, the PumpSwap pools agreed, so side A won). `payout` paid the $2 side-A entry $3 (`xMs6ZEMHabLaWSNS9sEW6b2em9yXZmFdGNFcv4rxHuaAC5jrb4oiqPr3bkz9DKgdkmEG75L5XCF69FY8eqVhBJC`) and closed the $1 side-B entry with nothing to pay (`4Efw4ynZMQrXRcnNuDZx13uP1AqrFAewG26QaaXA1DVGCi97sCvEGCFPTSNaVS1vQapFJYp5S9fv6BtLibT7zdQx`)
- First `close_showdown` on mainnet, 2026-12-11 at 05:16:50 UTC: showdown 0 (settled and paid out on 2026-12-09) was closed with an empty vault, so no dust moved, and its rent went back to the keeper: `5ymGrrDxtJr56xura1VbKYyxXkCbJauqzv2dL9T5AXt8BKN69BHujhv1YuUm9AXz8EDP43eLEBqpgqgXD6ua8W1L`
- Deployed 2026-12-09 (slot 479380086; first build, sha256 `b7f5bf3334c49dbf0b5bbff64fda27b3fc9122befe52ae36fa7113b2cd963cd7`, kept in `deploy/mainnet-2026-12-09/` as the rollback): https://solscan.io/account/7UMbXnCUJGY3chDe9uxEi6AorFcA4R39rbhoaaX7VbeL. The on-chain program data of that first deploy matched its build byte for byte (`solana program dump`, then sha256 over the program length).

`sdk/idl/sela_showdowns.json` is the localnet IDL. The SDK and the demo use it to decode accounts. `deploy/mainnet/sela_showdowns.idl.json` is the IDL of the mainnet build. The two differ only in the keeper address.

## Run it yourself

Requirements: Node 24 and pnpm. Rust and Anchor are needed only to rebuild the program.

```sh
pnpm install
export COINGECKO_API_KEY=...   # a CoinGecko API key
export COINGECKO_PLAN=demo     # "demo" for a free demo key, "pro" for a paid key
```

`.env.example` lists every variable the demo and the keeper read. Nothing loads a `.env` file by itself, so export the values in your shell (or `cp .env.example .env`, fill it in, and run `set -a; . ./.env; set +a`; leave unused names out, because an empty `COINGECKO_PLAN` is rejected). `SOLANA_RPC_URL` is optional for the demo (default: the public mainnet RPC). The demo needs no wallet and no funds.

```sh
pnpm demo                      # real data, waits 10 minutes (--minutes N to change)
pnpm demo --simulated-move 3   # no waiting; labelled simulated move
```

The demo runs the program inside LiteSVM (the committed localnet build `demo/program/sela_showdowns.so`, sha256 `f52e5a037881778d5db6aadb47d08a0a7105cbfeb8922e9705dbc13a2b2a4730`). It takes two real PumpSwap pools from mainnet and real CoinGecko prices. It picks a pair with the keeper's rules, creates a showdown, lets three test wallets enter, locks, waits, settles, pays out, and prints the winner or the void reason, CoinGecko versus pool growth for both tokens, and each wallet's payout. A void result ("CoinGecko and the pools disagree") is a normal outcome of the rules.

With `--simulated-move 3`, the real start data is locked, then a +3% move is applied to token A only, on its CoinGecko price and its pool's reserves. The output says "SIMULATED MOVE (not market data)". The default path never uses simulated numbers.

The pair picker calls the megafilter endpoint with a demo-plan key. Whether the free demo plan serves it is not tested in this repo. If it returns an HTTP error, use a paid plan key (`COINGECKO_PLAN=pro`).

Program tests (offline, LiteSVM, need Rust and a built localnet program):

```sh
anchor build -- --features localnet
cargo test --features localnet
```

TypeScript checks: `pnpm typecheck` and `pnpm test`.

Keeper (needs `SOLANA_RPC_URL`, `COINGECKO_API_KEY`, `KEEPER_KEYPAIR` as a path to a keypair file, and optionally `SHOWDOWNS_PROGRAM_ID`, `KEEPER_TICK_SECONDS`). Unlike the demo, the keeper has no RPC default. `pick` sends nothing, so any keypair works for it; a throwaway one is enough:

```sh
export SOLANA_RPC_URL=https://api.mainnet-beta.solana.com
node -e "const {Keypair}=require('@solana/web3.js');require('fs').writeFileSync('keeper-throwaway.json',JSON.stringify(Array.from(Keypair.generate().secretKey)))"
export KEEPER_KEYPAIR=keeper-throwaway.json
```

`--dry-run` simulates and never sends:

```sh
pnpm keeper pick --pairs 2
pnpm keeper create --dry-run
pnpm keeper lock <id> --dry-run
pnpm keeper settle <id> --dry-run
pnpm keeper payout <id> --dry-run
pnpm keeper run --dry-run
```

The production keeper runs inside the Sela app's worker: it picks pairs with the same CoinGecko rules, creates each market at its first entry, posts prices at lock and settle, pays out, records results, and closes a day after the end. This `keeper/` CLI is the reference implementation and for local and demo use. Do not use `create` or `run` against mainnet after the upgrade: they pick the next id (max + 1) and would re-create closed ids.

Only the mainnet keeper key can act on the mainnet program, so a judge's key cannot send real transactions there. Use `--dry-run`, or build the localnet program.

## Built from Dec 1, 2026

- Everything in this repo: the program, the SDK, the keeper, the demo and the mainnet build. The git history starts on 2026-12-03.
- In the Sela app: the Showdowns tab, the Showdown page, the pick sheet and the money path that enters a showdown. This code is private and shown in the [demo video](https://youtu.be/Z5NwMC2NHI8).
- On 2026-12-10: the program upgrade (lazy markets: a market is created at its first entry; `close_showdown`), with the keeper work moved into the Sela app's worker.
- Before Dec 1, Sela already had spot trading, perps, outcomes and the other app features. They are not part of this entry.

## Screenshots

From the Sela app on Solana mainnet, 2026-12-09 (smoke accounts, real stakes of $1–$3, prices by CoinGecko).

![The Showdowns tab](docs/screenshots/tab.png)
![A settled showdown page](docs/screenshots/page.png)
![The pick sheet](docs/screenshots/pick.png)

## Attribution

Data by CoinGecko API: https://www.coingecko.com/en/api

Team X handles: [@hangome_sol](https://x.com/hangome_sol)
