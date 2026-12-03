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
