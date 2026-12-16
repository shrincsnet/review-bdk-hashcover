# bdk-hashcover

A fork of BDK's wallet library, [`bdk_wallet`](https://github.com/bitcoindevkit/bdk_wallet), that receives to and spends from Pay-to-Merkle-Root outputs (P2MR, BIP 360) with secp256k1 and SHRINCS keys, under the rules of the Hashcover node.

Everything else is BDK as of upstream commit `a34ca30c173fdeb945035c229526ddc7d410f721`. The crate keeps the name `bdk_wallet`.

## Status

Experimental, unaudited, and not for real funds. SHRINCS has no published security proof, the opcode byte `0xd2` of `OP_CHECKSHRINCS` is provisional, and the rules can still change.

## What it adds

- `crates/shrincs` (`bdk_shrincs`): SHRINCS keys and signatures, on the compact stateful path (548 bytes and up) and the stateless path (5,777 bytes).
- `bdk_wallet::p2mr`: `wallet_descriptors` builds a receive and a change descriptor, `mr({pk_mr(<account>/0/*),pk_mr(shrincs(<shrincs>))})` and the same with `/1/*`, for `Wallet::create`. Every address gets a new ECC key and shares one SHRINCS key, and has two spending paths, `<x-only key> OP_CHECKSIG` and `<SHRINCS key> OP_CHECKSHRINCS`. `wallet_descriptor` builds one fixed address, for `Wallet::create_single`. `sign_ecc_xpriv`, `sign_ecc` and `sign_shrincs` sign PSBTs, and `verify_p2mr_input` checks a spend. Because the SHRINCS key is shared, every spend reveals it: an ECC spend shows the SHRINCS leaf's hash and a SHRINCS spend shows the key. Anyone can therefore link all of a wallet's spends to each other. Fresh addresses from `wallet_descriptors` do not show it before they are spent; payments to the one address of `wallet_descriptor` are linked by reuse anyway.
- `bdk_wallet::shrincs`: the SHRINCS signer and its state stores. A stateful SHRINCS signature uses a one-time key that must never be used twice, so the signer records each one before it signs, and signs statelessly when it has no state.

## The miniscript branch

BDK's wallet takes its descriptors from rust-miniscript, which has no descriptor for P2MR outputs. The `miniscript` branch of this repository is rust-miniscript 12.3.8 with an `mr()` descriptor, and `Cargo.toml` pins it by commit.

Miniscript support inside `mr()` is limited: a leaf is either `pk_mr(KEY)`, one key, or `multi_mr(k,KEY,...)`, k of n keys that may mix ECC and SHRINCS. Other miniscript, such as timelocks (`older`, `after`), hash locks and `and`/`or` combinations, is not supported in P2MR leaves. Every other descriptor type works as in rust-miniscript 12.3.8.

## Tests

```sh
cargo test --workspace
```

`tests/p2mr_vectors.rs` and `crates/shrincs/tests/node_vectors.rs` check addresses, signature hashes and signatures against the Hashcover node's test vectors. `tests/p2mr.rs` spends both paths through a PSBT. See `tests/data/README.md` for where the vectors come from.

`tests/bip360_vectors.rs` checks P2MR spends against BIP 360's test vectors (see `tests/data/bip360/README.md`). `tests/p2mr_regtest.rs` (a Hashcover regtest node) and `tests/p2mr_electrum.rs` (SHRINCSnet over Electrum) are ignored by default; their file headers say how to run them.

## Credits

- **BDK:** `bdk_wallet`, and everything in this repository not listed below, by the Bitcoin Dev Kit contributors (`https://github.com/bitcoindevkit/bdk_wallet`).
- **P2MR and SHRINCS in BDK, `bdk_shrincs`, and the `mr()` descriptor:** by Portland.HODL, with `bdk_shrincs` brought to SHRINCS 0.2.0 by russeree (`https://github.com/shrincsnet/bdk-dev`, commit `6c7e049a3416cc3ff1b635511419d62daefa0aec`, and `https://github.com/shrincsnet/rust-miniscript-dev`, branch `p2mr`, commit `5365f5e14b8cd98ed564e226441faf93ed03565c`).
- **P2MR (BIP 360):** specified by Hunter Beast, Ethan Heilman and Isabel Foxen Duke.
- **SHRINCS:** specified by conduition, Ethan Heilman, Mikhail Kudinov, Oleksandr Kurbatov, Jonas Nick and remix7531 (draft BIP, `https://github.com/SHRINCS`).
- **`OP_CHECKSHRINCS`:** specified by Brandon Black (`https://github.com/bitcoin-hashcover/bips`, branch `p2mr-checkshrincs`).
- **Test vectors:** from the Hashcover node (`https://github.com/bitcoin-hashcover/bitcoin`, commit `81b42da2ec52a6f0a7514cc5867e3a6d68ec232b`), a fork of Bitcoin Core. Portland.HODL contributed its SHRINCS verification and the SHRINCS vectors.
- **BIP 360 test vectors:** by the authors of BIP 360 (`https://github.com/bitcoin/bips`, commit `c1adae92e056679a24d0849d46a9909e5f3cbf93`, folder `bip-0360/ref-impl/common/tests/data/`).
- **rust-miniscript, rust-bitcoin and rust-secp256k1:** by their contributors.

## Licence

MIT or Apache-2.0, at your option, as BDK (`LICENSE`, `LICENSE-MIT`, `LICENSE-APACHE`). The Hashcover node's vectors are under its MIT licence; the BIP 360 vectors are under the 3-clause BSD licence (text in `tests/data/bip360/README.md`).
