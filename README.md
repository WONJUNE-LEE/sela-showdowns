# Sela Showdowns

Solana (Anchor) program for user-vs-user USDC pools on "token A vs token B:
which rises more between lock and end".

## Build

Exactly one of the features `localnet` (test keeper) or `mainnet` must be on.

```sh
anchor build -- --features localnet
anchor build -- --features mainnet
```

## Test

Offline LiteSVM tests against the `localnet` build:

```sh
anchor test -- --features localnet
# or, after `anchor build -- --features localnet`:
cargo test --features localnet
```

Refresh the mainnet pool fixtures (public RPC and GeckoTerminal):

```sh
python3 scripts/fetch-fixtures.py
```

## TypeScript client, keeper and demo

Node 24 and pnpm. `pnpm install` once.

- `sdk/`: client for the program (PDAs, the five instruction builders, account decoders,
  `effectiveStatus`, `winnerPayout`, and a `getProgramAccounts` reader). The IDL copy is
  `sdk/idl/sela_showdowns.json`.
- `keeper/`: the service we run (`pnpm keeper <command>`; env names in `.env.example`).
  `pick` chooses pairs from CoinGecko on-chain data and prints the reason for each pick;
  `create`, `lock <id>`, `settle <id>`, `payout <id>`, and `run` (the loop). `--dry-run`
  simulates and never sends. Pair rules live in `keeper/constants.ts`.
  Tests: `pnpm test`.
- `demo/`: a live replay with no wallet and no funds.

### Live replay demo

The demo runs the built program inside LiteSVM, takes two real PumpSwap pools from mainnet,
and uses real CoinGecko prices at lock and at settle. It needs a CoinGecko API key (demo or
pro) and the `localnet` build of the program:

```sh
anchor build -- --features localnet
pnpm install
export COINGECKO_API_KEY=...        # a CoinGecko demo or pro key
export COINGECKO_PLAN=demo          # or pro
# optional: SOLANA_RPC_URL (defaults to the public mainnet RPC)
pnpm demo                            # waits 3 minutes of real time; --minutes 1 for a quick run
```

It picks a pair with the keeper's rules, creates a showdown, lets three test wallets enter
(USDC is minted inside LiteSVM at the real USDC address), locks with the real start data,
waits, re-reads the real pools and prices, settles, pays out, and prints the winner or the
void reason, CoinGecko versus pool growth for both tokens, and each wallet's payout.
A void result ("CoinGecko and the pools disagree") is a normal outcome of the program's rules.

Data by CoinGecko API.
