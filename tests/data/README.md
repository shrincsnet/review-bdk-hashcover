# Script-asset subset vectors

`pq_script_assets_subset.json` holds 16 entries extracted unchanged from the hashcover Bitcoin node repository (`src/test/data/pq_script_assets.json`).

- Repository: `https://github.com/bitcoin-hashcover/bitcoin`
- Commit: `81b42da2ec52a6f0a7514cc5867e3a6d68ec232b`
- Source file SHA-256: `c7c06f3b206dbc9cdab6c88ba3c9620e5bbba920b13ec8301441d441b4467642`
- Selection: 16 entries selected by exact `"comment"` (all 10 `p2mr/*` entries covering valid/invalid ECC, SHRINCS, depth 128/129, and malformed control blocks, plus 6 `checkshrincs/single:*` entries covering `SIGHASH_DEFAULT`, stateless 5,777-byte signatures, `key_version` `0x00`, empty context, wrong key, and altered byte), serialized in source order with sorted object keys (`json.dumps(entry, sort_keys=True)`).
- Subset SHA-256: `0974c274faeefacd27404f3a66978f56622f55ad5550d751b11d6e3113bff408`
