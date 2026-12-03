#!/usr/bin/env python3
"""Fetch test fixtures: real PumpSwap pools and their vaults from Solana mainnet.

Usage: python3 scripts/fetch-fixtures.py [POOL ...]

For each pool this stores the pool account, its base and quote vault token
accounts (read in one getMultipleAccounts call, so all from the same slot) and,
for the price-formula test, the numbers of the pool's latest PumpSwap
`BuyEvent` (so the test can replay one real trade). Uses only the public RPC
and the Python standard library. Output:
programs/sela-showdowns/tests/fixtures/pools.json
"""
import base64
import json
import pathlib
import struct
import sys
import time
import urllib.request

RPC = "https://api.mainnet-beta.solana.com"
OUT = pathlib.Path(__file__).resolve().parent.parent / "programs/sela-showdowns/tests/fixtures/pools.json"

# Two plain pools (one with a Token-2022 base) and one boosted pool
# (positive virtual_quote_reserves).
DEFAULT_POOLS = {
    "4w2cysotX6czaUGmmWg13hDpY4QEMG2CzeKYEQyK9Ama": "TROLL/SOL",
    "FnzKY6x7entQ1eR3D225dQyT7ybfka4PskBMQhb8L3CC": "ANSEM/SOL",
    "HAUVBmNthCFmG9SRXMvZ1GAXNpU955hkPdSAsC2cx4C8": "JOB/SOL",
}

B58 = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"


def b58(raw: bytes) -> str:
    n = int.from_bytes(raw, "big")
    out = ""
    while n:
        n, r = divmod(n, 58)
        out = B58[r] + out
    return "1" * (len(raw) - len(raw.lstrip(b"\0"))) + out


def rpc(method, params):
    time.sleep(1.0)  # stay polite with the public endpoint
    body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).encode()
    request = urllib.request.Request(RPC, body, {"content-type": "application/json"})
    with urllib.request.urlopen(request) as resp:
        reply = json.load(resp)
    if "error" in reply:
        raise RuntimeError(f"{method}: {reply['error']}")
    return reply["result"]


def b58decode(text: str) -> bytes:
    n = 0
    for ch in text:
        n = n * 58 + B58.index(ch)
    raw = n.to_bytes((n.bit_length() + 7) // 8, "big")
    return b"\0" * (len(text) - len(text.lstrip("1"))) + raw


BUY_EVENT = bytes([103, 244, 82, 31, 44, 245, 119, 119])


def parse_buy_event(event: bytes):
    """The fields of PumpSwap's BuyEvent (see its IDL) that replay the trade."""
    u64 = lambda at: struct.unpack_from("<Q", event, at)[0]
    # Offsets: timestamp 0, base_amount_out 8, pool reserves 40 and 48,
    # quote_amount_in 56, user_quote_amount_in 104 (the smaller of the two is
    # what went into the curve, net of fees, whichever buy instruction ran). Then
    # 7 pubkeys, 2 u64, a bool, 5 u64, the ix_name string, 4 u64 and the i128.
    name_at = 56 + 56 + 7 * 32 + 16 + 1 + 40
    name_len = struct.unpack_from("<I", event, name_at)[0]
    vqr_at = name_at + 4 + name_len + 4 * 8
    return {
        "pool_base_token_reserves": u64(40),
        "pool_quote_token_reserves": u64(48),
        "quote_amount_in": u64(56),
        "user_quote_amount_in": u64(104),
        "base_amount_out": u64(8),
        "virtual_quote_reserves": str(int.from_bytes(event[vqr_at:vqr_at + 16], "little", signed=True)),
    }


def latest_buy(pool):
    """Finds the newest BuyEvent among the pool's recent transactions."""
    for sig in rpc("getSignaturesForAddress", [pool, {"limit": 20, "commitment": "confirmed"}]):
        if sig["err"]:
            continue
        tx = rpc("getTransaction", [sig["signature"], {"encoding": "json", "commitment": "confirmed", "maxSupportedTransactionVersion": 1}])
        if tx is None:
            continue
        # Anchor emits events through a self-CPI: 8-byte tag, then the event.
        for inner in tx["meta"].get("innerInstructions") or []:
            for ix in inner["instructions"]:
                data = b58decode(ix["data"])
                if data[8:16] == BUY_EVENT:
                    return {"signature": sig["signature"], "slot": sig["slot"], **parse_buy_event(data[16:])}
    return None


def accounts(addresses):
    res = rpc("getMultipleAccounts", [addresses, {"encoding": "base64", "commitment": "confirmed"}])
    out = []
    for address, value in zip(addresses, res["value"]):
        out.append({
            "address": address,
            "owner": value["owner"],
            "lamports": value["lamports"],
            "data": value["data"][0],
        })
    return res["context"]["slot"], out


def main():
    pools = {p: p for p in sys.argv[1:]} or DEFAULT_POOLS
    fixtures = []
    for pool, name in pools.items():
        _, (pool_acc,) = accounts([pool])
        data = base64.b64decode(pool_acc["data"])
        base_vault, quote_vault = b58(data[139:171]), b58(data[171:203])
        slot, (pool_acc, base_acc, quote_acc) = accounts([pool, base_vault, quote_vault])
        fixtures.append({
            "name": name,
            "slot": slot,
            "pool": pool_acc,
            "base_vault": base_acc,
            "quote_vault": quote_acc,
            "latest_buy": latest_buy(pool),
        })
        print(f"{name}: slot {slot}")
    OUT.write_text(json.dumps({"pools": fixtures}, indent=1) + "\n")
    print(f"wrote {OUT}")


if __name__ == "__main__":
    main()
