# Sela Showdowns

Solana (Anchor) program for user-vs-user USDC pools on "token A vs token B:
which rises more between lock and end".

Showdown and vault accounts are never closed: their small rent is the keeper's cost, and no admin can move any vault balance. The keeper lists all program accounts each tick (fine at this scale).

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

Refresh the mainnet pool fixtures (public RPC):

```sh
python3 scripts/fetch-fixtures.py
```

## TypeScript client, keeper and demo

Node 24 and pnpm. `pnpm install` once.

- `sdk/`: client for the program (PDAs, the five instruction builders, account decoders,
  `effectiveStatus`, and a `getProgramAccounts` reader). The IDL copy is
  `sdk/idl/sela_showdowns.json`.
  `sdk/idl/` comes from the `localnet` build; regenerate it from the `mainnet` build at deploy.
- `keeper/`: the service we run (`pnpm keeper <command>`; env names in `.env.example`).
  `pick` chooses pairs from CoinGecko on-chain data and prints the reason for each pick;
  `create`, `lock <id>`, `settle <id>`, `payout <id>`, and `run` (the loop). `--dry-run`
  simulates and never sends. Pair rules live in `keeper/constants.ts`.
  Tests: `pnpm test`.
- `demo/`: a live replay with no wallet and no funds.

### Live replay demo

The demo runs the program inside LiteSVM, takes two real PumpSwap pools from mainnet, and uses
real CoinGecko prices at lock and at settle. It needs a CoinGecko API key (demo or pro). The
`localnet` build of the program is committed at `demo/program/sela_showdowns.so`
(sha256 `f52e5a037881778d5db6aadb47d08a0a7105cbfeb8922e9705dbc13a2b2a4730`); to use your own build instead, run
`anchor build -- --features localnet` and pass `--program target/deploy/sela_showdowns.so`.

```sh
pnpm install
export COINGECKO_API_KEY=...        # a CoinGecko demo or pro key
export COINGECKO_PLAN=demo          # or pro
# optional: SOLANA_RPC_URL (defaults to the public mainnet RPC)
pnpm demo                            # real data; waits 10 minutes (--minutes N to change)
pnpm demo --simulated-move 3         # no waiting: real start data, then a SIMULATED +3% on token A only
```

`--simulated-move` is for seeing the winner path quickly: after the real start data is locked,
the same declared move is applied to token A's CoinGecko price and its pool's effective reserves
(token B unchanged), labelled "SIMULATED MOVE (not market data)". The default path never uses
simulated numbers.

It picks a pair with the keeper's rules, creates a showdown, lets three test wallets enter
(USDC is minted inside LiteSVM at the real USDC address), locks with the real start data,
waits, re-reads the real pools and prices, settles, pays out, and prints the winner or the
void reason, CoinGecko versus pool growth for both tokens, and each wallet's payout.
A void result ("CoinGecko and the pools disagree") is a normal outcome of the program's rules.

Data by CoinGecko API.
