# Next mainnet build (not deployed)

- The upgrade that adds `close_showdown` (and the idempotent `create_showdown`). `deploy/mainnet/` stays the record of the
  deployed build and the rollback until this one is deployed.
- Built with `anchor build -- --features mainnet` (Anchor 1.2.2, Solana CLI 4.1.2); a rebuild gives the same bytes.
- `sela_showdowns.so` sha256 `4b04e294ce1d608630fd7c5f9d2580029a985afd820036021d33a37d7b384772` (266,680 bytes, 19,896 more than
  the deployed build, so the program data account needs extending); `sela_showdowns.idl.json` is the IDL of that build.
