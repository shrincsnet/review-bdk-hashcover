use alloc::vec::Vec;

use bitcoin::Script;
use bitcoin::taproot::TAPROOT_ANNEX_PREFIX;

use crate::Wallet;
use crate::shrincs::{PublicKey, Structure, counter_of};

use super::{MrKey, MrLeaf, ShrincsPk, split_sig_and_sighash};

/// Returns the highest stateful SHRINCS counter observed for `key` on a spend of a known wallet
/// output, or `None` if no matching input was found.
///
/// Scans every transaction in [`Wallet::tx_graph`], including replaced or conflicting ones.
/// Each input must reference a known output whose script belongs to the wallet and carry a
/// witness matching the `pk_mr(shrincs(key))` leaf built by
/// [`wallet_descriptor`](super::wallet_descriptor). Stateless signatures, ECC spends, and
/// other keys' spends are ignored.
///
/// This scan parses witness encodings without verifying signatures, so it trusts the
/// transactions the wallet was given. It can miss signatures when a previous output is missing,
/// its address is undiscovered, or a spend was never published, so `None` does not show that a
/// counter is unused. Use it only as a warning that another signer may be active. Never use it
/// to grant, resume or lower a counter.
pub fn highest_used_counter(wallet: &Wallet, key: &PublicKey, structure: Structure) -> Option<u64> {
    let target = MrLeaf::single(MrKey::Shrincs(ShrincsPk::from_bytes(key.to_bytes()))).encode();
    wallet
        .tx_graph()
        .full_txs()
        .filter_map(|tx_node| {
            tx_node
                .tx
                .input
                .iter()
                // An address can enter the lookahead after its output was first seen.
                // Check the current script set even if the outpoint was never indexed.
                .filter(|txin| {
                    wallet
                        .tx_graph()
                        .get_txout(txin.previous_output)
                        .is_some_and(|prevout| wallet.is_mine(prevout.script_pubkey.clone()))
                })
                .filter_map(|txin| input_counter(&txin.witness, target.as_script(), structure))
                .max()
        })
        .max()
}

fn input_counter(
    witness: &bitcoin::Witness,
    target_script: &Script,
    structure: Structure,
) -> Option<u64> {
    let items: Vec<&[u8]> = witness.iter().collect();
    if items.len() < 2
        || (items.len() >= 3 && items[items.len() - 1].first() == Some(&TAPROOT_ANNEX_PREFIX))
    {
        return None;
    }
    let script = Script::from_bytes(items[items.len() - 2]);
    let stack = &items[..items.len() - 2];
    if stack.len() != 1 || script != target_script {
        return None;
    }
    let element = stack[0];
    let expected_len = bdk_shrincs::signature_len_from_indicator(*element.first()?);
    let (sig, _) = split_sig_and_sighash(element, expected_len)?;
    counter_of(structure, bdk_shrincs::signature_kind(sig)?)
}
