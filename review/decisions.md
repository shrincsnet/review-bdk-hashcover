# Proposal & Decision Index — `SatoshiPortal/bdk-hashcover`

| Bucket | Slug | Severity | Findings | Title / Question | Rationale |
| --- | --- | --- | --- | --- | --- |
| `decision_issue` | `p2mr-sighash-type-policy` | medium | FND-050023, FND-046636, FND-065535 | Decide the signer policy for non-ALL and ANYONECANPAY sighash types in P2MR signing | All three findings concern how sighash types are handled in the same signing code. The fix for each depends on one upstream policy: whether to default-reject, opt in, or support ANYONECANPAY, and what fee-verification claims hold under it. Fixing the prevout collection for ANYONECANPAY would contradict a default-reject policy, so the decision comes first. |
| `decision_issue` | `fix-p2mr-psbt-deep-leaf-deserialize` | low | FND-047551 | Decide how to handle P2MR leaves deeper than 31 in PSBT control-block storage | The fix alternatives differ in compatibility: changing the PSBT proprietary key layout is a format decision, and capping depth is a descriptor policy decision. Neither should be coded before maintainers choose. |
| `decision_issue` | `multi-mr-weight-limit-policy` | low | FND-048485 | Decide whether to reject or warn on multi_mr leaves that exceed weight limits | Hard-rejecting versus warning is a policy choice that affects descriptor compatibility, and the check could live in the miniscript fork or in the wallet. |
