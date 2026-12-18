# Independent Review Dossier — `SatoshiPortal/bdk-hashcover`

Pinned base commit: `30a15c6995f0` · Generated: `2026-12-18T00:51:05.477Z` · Source: [shrincs.review](https://shrincs.review/findings/)

This branch (`review-dossier`) records how **33** confirmed findings were consolidated into **17** verified Draft PRs and **3** grouped design-decision issues, leaving `main` byte-for-byte identical to the pinned commit.

## Verified Draft PRs

| PR | Branch | Severity | Findings | Summary |
| --- | --- | --- | --- | --- |
| [#64](https://github.com/shrincsnet/review-bdk-hashcover/pull/64) | `proposal/only-witness-utxo-segwit-v0-docs-check` | medium | [FND-065537](https://shrincs.review/findings/FND-065537/) | Fix the only_witness_utxo and check_prevouts mismatch for segwit-v0 inputs |
| [#61](https://github.com/shrincsnet/review-bdk-hashcover/pull/61) | `proposal/sign-shrincs-preflight-before-reserve` | low | [FND-046646](https://shrincs.review/findings/FND-046646/), [FND-047554](https://shrincs.review/findings/FND-047554/) | Validate all PSBT inputs and leaf matches before reserving SHRINCS counters |
| [#60](https://github.com/shrincsnet/review-bdk-hashcover/pull/60) | `proposal/harden-file-state-store-lock-and-exhaustion` | medium | [FND-050286](https://shrincs.review/findings/FND-050286/), [FND-046596](https://shrincs.review/findings/FND-046596/) | Make FileStateStore lock release and exhaustion marking race-safe |
| [#54](https://github.com/shrincsnet/review-bdk-hashcover/pull/54) | `proposal/add-p2mr-spend-tests` | informational | [FND-046761](https://shrincs.review/findings/FND-046761/) | Add P2MR spend tests for threshold leaves, fee bumps and foreign UTXOs |
| [#53](https://github.com/shrincsnet/review-bdk-hashcover/pull/53) | `proposal/verify-psbt-script-before-finalize` | low | [FND-047589](https://shrincs.review/findings/FND-047589/) | Check script_pubkey before finalizing PSBT inputs from fallback key origins |
| [#52](https://github.com/shrincsnet/review-bdk-hashcover/pull/52) | `proposal/harden-state-store-file-creation` | medium | [FND-050289](https://shrincs.review/findings/FND-050289/) | Create SHRINCS state files without following symlinks |
| [#51](https://github.com/shrincsnet/review-bdk-hashcover/pull/51) | `proposal/durable-state-write-and-lock-release` | medium | [FND-050612](https://shrincs.review/findings/FND-050612/), [FND-047231](https://shrincs.review/findings/FND-047231/) | Make state writes and lock release durable across power loss |
| [#50](https://github.com/shrincsnet/review-bdk-hashcover/pull/50) | `proposal/shrincs-key-import-validation` | low | [FND-052015](https://shrincs.review/findings/FND-052015/), [FND-049417](https://shrincs.review/findings/FND-049417/) | Validate imported SHRINCS secret keys and align the size estimator with signing |
| [#49](https://github.com/shrincsnet/review-bdk-hashcover/pull/49) | `proposal/psbt-updater-origin-conflict` | low | [FND-047235](https://shrincs.review/findings/FND-047235/) | Report an error when one x-only key has two different BIP32 origins in mr() PSBT updates |
| [#48](https://github.com/shrincsnet/review-bdk-hashcover/pull/48) | `proposal/p2mr-verifier-scriptsig-and-docs` | low | [FND-050652](https://shrincs.review/findings/FND-050652/), [FND-047708](https://shrincs.review/findings/FND-047708/) | Reject non-empty scriptSig in P2MR verifiers and document trusted prevouts |
| [#47](https://github.com/shrincsnet/review-bdk-hashcover/pull/47) | `proposal/p2mr-sighash-cache-and-aux-tests` | low | [FND-049136](https://shrincs.review/findings/FND-049136/), [FND-047672](https://shrincs.review/findings/FND-047672/) | Reuse one SighashCache per transaction and add shared-aux signing tests |
| [#46](https://github.com/shrincsnet/review-bdk-hashcover/pull/46) | `proposal/p2mr-marker-validation-before-prevouts` | low | [FND-047243](https://shrincs.review/findings/FND-047243/) | Verify P2MR markers before has_leaves aborts signing on non-P2MR inputs |
| [#45](https://github.com/shrincsnet/review-bdk-hashcover/pull/45) | `proposal/mrtree-combine-height-and-leaf-caps` | low | [FND-053662](https://shrincs.review/findings/FND-053662/), [FND-065900](https://shrincs.review/findings/FND-065900/) | Cap MrTree depth and leaf count in combine and cache subtree height |
| [#44](https://github.com/shrincsnet/review-bdk-hashcover/pull/44) | `proposal/mr-weight-and-duplicate-key-fixes` | low | [FND-048053](https://shrincs.review/findings/FND-048053/), [FND-050451](https://shrincs.review/findings/FND-050451/) | Fix mr() max satisfaction weight off-by-one and panics on derived duplicate keys |
| [#43](https://github.com/shrincsnet/review-bdk-hashcover/pull/43) | `proposal/mr-tree-parse-roundtrip` | low | [FND-048677](https://shrincs.review/findings/FND-048677/) | Make mr() strings parsed by Tree::from_str accepted by FromTree for Mr |
| [#42](https://github.com/shrincsnet/review-bdk-hashcover/pull/42) | `proposal/descriptor-key-depth-overflow-guard` | low | [FND-047991](https://shrincs.review/findings/FND-047991/) | Reject descriptor keys that would derive past BIP 32 depth 255 instead of panicking |
| [#41](https://github.com/shrincsnet/review-bdk-hashcover/pull/41) | `proposal/psbt-finalizer-p2mr-integrity` | medium | [FND-050386](https://shrincs.review/findings/FND-050386/), [FND-047575](https://shrincs.review/findings/FND-047575/), [FND-050028](https://shrincs.review/findings/FND-050028/) | Harden PSBT finalization: validate P2MR signatures and preserve unrelated fields |

## Grouped Design-Decision Issues

| Issue | Severity | Findings | Decision needed |
| --- | --- | --- | --- |
| [#69](https://github.com/shrincsnet/review-bdk-hashcover/issues/69) | medium | [FND-050023](https://shrincs.review/findings/FND-050023/), [FND-046636](https://shrincs.review/findings/FND-046636/), [FND-065535](https://shrincs.review/findings/FND-065535/) | Should P2MR signers refuse SIGHASH_NONE, SINGLE and ANYONECANPAY by default, and how should they handle missing or false UTXO data on other inputs when ANYONECANPAY is used? |
| [#70](https://github.com/shrincsnet/review-bdk-hashcover/issues/70) | low | [FND-047551](https://shrincs.review/findings/FND-047551/) | Should P2MR PSBTs support Merkle depths 32 to 128 by changing how control blocks are stored, or should the maximum depth be capped at 31? |
| [#71](https://github.com/shrincsnet/review-bdk-hashcover/issues/71) | low | [FND-048485](https://shrincs.review/findings/FND-048485/) | Should wallet creation and transaction building reject, warn about, or ignore multi_mr leaves whose maximum spend weight exceeds the standard (400,000 WU) or block (4,000,000 WU) limit? |

## Dossier Index

- [decisions.md](decisions.md) — Disposition of every consolidated proposal and decision group
- [screening.tsv](screening.tsv) — Machine-readable screening table covering 100% of screened findings
- [validation.md](validation.md) — Test commands, pass counts, and 3-way combined compatibility check
