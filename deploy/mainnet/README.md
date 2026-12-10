# Mainnet build

- Program id `7UMbXnCUJGY3chDe9uxEi6AorFcA4R39rbhoaaX7VbeL`; keeper `HJE1QkAjHY8HWisSiQzC6eq4C5iHVA6xBHMcVZuBE8jz`;
  upgrade authority `BkEKwoC4oQToYdX8ZkTmnvBGXGCwFynCvUYmzJfX4c5m` (kept by the Sela team; the program stays upgradeable).
- Built with `anchor build -- --features mainnet` (Anchor 1.2.2, Solana CLI 4.1.2); a rebuild gives the same bytes.
- The upgrade of 2026-12-10: `create_showdown` is idempotent, and `close_showdown` is new. Account layouts are unchanged.
- `sela_showdowns.so` sha256 `4b04e294ce1d608630fd7c5f9d2580029a985afd820036021d33a37d7b384772` (266,680 bytes, 19,896 more than the build of 2026-12-09, so the program data account was extended); `sela_showdowns.idl.json` is the IDL of that build.
- Upgraded on 2026-12-10: slot 479642104, transaction `3KLWx1Riq2Hw6r58ZgRGBWCKsg39nH3r9J3mWbK5CrVy4AhjjyYs4bdkSbZRCrcVzZfg6v4ir4CLn9yuZq94ojD9`; a `solana program dump` matches the sha256 above byte for byte (sha256 over the program length)
- History: the first build was deployed 2026-12-09 (slot 479380086). It is kept in `deploy/mainnet-2026-12-09/` as the rollback.
