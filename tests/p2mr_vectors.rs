//! P2MR and `OP_CHECKSHRINCS` verification against the hashcover node's script-asset vectors.

use core::str::FromStr;

use bdk_wallet::bitcoin::consensus::deserialize;
use bdk_wallet::bitcoin::hashes::Hash as _;
use bdk_wallet::bitcoin::hex::FromHex;
use bdk_wallet::bitcoin::opcodes::all::OP_CHECKSIG;
use bdk_wallet::bitcoin::secp256k1::{Keypair, Message, Secp256k1, schnorr};
use bdk_wallet::bitcoin::sighash::Prevouts;
use bdk_wallet::bitcoin::taproot::{LeafVersion, TapLeafHash, TaprootBuilder};
use bdk_wallet::bitcoin::{
    Network, Script, ScriptBuf, TapSighashType, Transaction, TxOut, Witness, WitnessProgram,
    WitnessVersion,
};
use bdk_wallet::miniscript::{Descriptor, DescriptorPublicKey};
use bdk_wallet::p2mr::{self, MrKey, MrLeaf, VerifyError};
use bdk_wallet::serde_json::{self, Value};
use bdk_wallet::shrincs::{self, Structure};

struct Vector {
    comment: String,
    tx: Transaction,
    prevouts: Vec<TxOut>,
    index: usize,
    witness: Vec<Vec<u8>>,
    is_valid: bool,
    error: Option<String>,
}

fn load_vectors() -> Vec<Vector> {
    let entries: Value = serde_json::from_str(include_str!("data/pq_script_assets_subset.json"))
        .expect("valid json");
    entries
        .as_array()
        .expect("array")
        .iter()
        .map(|e| {
            let tx_bytes = Vec::from_hex(e["tx"].as_str().unwrap()).unwrap();
            let prevouts = e["prevouts"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| deserialize(&Vec::from_hex(p.as_str().unwrap()).unwrap()).unwrap())
                .collect();
            let (witness_val, is_valid) = if let Some(s) = e.get("success") {
                (&s["witness"], true)
            } else {
                (&e["failure"]["witness"], false)
            };
            let witness = witness_val
                .as_array()
                .unwrap()
                .iter()
                .map(|w| Vec::from_hex(w.as_str().unwrap()).unwrap())
                .collect();
            Vector {
                comment: e["comment"].as_str().unwrap().to_owned(),
                tx: deserialize(&tx_bytes).unwrap(),
                prevouts,
                index: e["index"].as_u64().unwrap() as usize,
                witness,
                is_valid,
                error: e["error"].as_str().map(str::to_owned),
            }
        })
        .collect()
}

#[test]
fn p2mr_control_blocks_match_the_node() {
    let vectors = load_vectors();
    let p2mr: Vec<_> = vectors
        .iter()
        .filter(|v| v.comment.starts_with("p2mr/"))
        .collect();
    assert_eq!(p2mr.len(), 10);

    for v in &p2mr {
        let spk = &v.prevouts[v.index].script_pubkey;
        assert!(p2mr::is_p2mr(spk), "{}", v.comment);
        let script = Script::from_bytes(&v.witness[1]);
        let verified = p2mr::verify_p2mr_commitment(spk, script, &v.witness[2]);
        let expect_ok = matches!(
            v.comment.as_str(),
            "p2mr/secp: secp256k1 key, valid signature"
                | "p2mr/deep: a Merkle path of 128 nodes"
                | "p2mr/shrincs: SHRINCS key, stateful signature"
                | "p2mr/shrincs: SHRINCS key, stateless signature (5777 bytes)"
                | "p2mr/shrincs: SHRINCS key, invalid signature"
        );
        assert_eq!(verified.is_some(), expect_ok, "{}", v.comment);
        if expect_ok {
            let expected_leaf_hash = TapLeafHash::from_script(script, LeafVersion::TapScript);
            assert_eq!(verified, Some(expected_leaf_hash), "{}", v.comment);
        }
    }
}

#[test]
fn ecc_path_signature_hash_matches_the_node() {
    let vectors = load_vectors();
    let v = vectors
        .iter()
        .find(|v| v.comment == "p2mr/secp: secp256k1 key, valid signature")
        .unwrap();
    let script = Script::from_bytes(&v.witness[1]);
    let leaf = MrLeaf::parse_script(script).expect("ecc leaf");
    assert_eq!(leaf.keys().len(), 1);
    let MrKey::Ecc(pk) = leaf.keys()[0] else {
        panic!("expected ECC key");
    };
    assert_eq!(leaf.keys()[0].key_version(), p2mr::P2MR_KEY_VERSION_ECC);
    assert_eq!(leaf.encode().as_bytes(), script.as_bytes());

    let sighash = p2mr::p2mr_sighash(
        &v.tx,
        v.index,
        &Prevouts::All(&v.prevouts),
        leaf.leaf_hash(),
        &leaf.keys()[0],
        TapSighashType::Default,
    )
    .unwrap();
    let sig = schnorr::Signature::from_slice(&v.witness[0]).unwrap();
    Secp256k1::verification_only()
        .verify_schnorr(&sig, &Message::from(sighash), &pk)
        .unwrap();
}

#[test]
fn shrincs_path_signature_hash_matches_the_node() {
    let vectors = load_vectors();
    let entries: Vec<_> = vectors
        .iter()
        .filter(|v| {
            v.comment.starts_with("p2mr/shrincs:") || v.comment.starts_with("checkshrincs/single:")
        })
        .collect();
    assert_eq!(entries.len(), 9);

    for v in &entries {
        let script = Script::from_bytes(&v.witness[1]);
        let leaf = MrLeaf::parse_script(script).expect("shrincs leaf");
        assert_eq!(leaf.keys().len(), 1, "{}", v.comment);
        let MrKey::Shrincs(mr_pk) = leaf.keys()[0] else {
            panic!("expected SHRINCS key in {}", v.comment);
        };
        assert_eq!(leaf.keys()[0].key_version(), p2mr::P2MR_KEY_VERSION_SHRINCS);
        assert_eq!(leaf.encode().as_bytes(), script.as_bytes(), "{}", v.comment);

        let sighash = p2mr::p2mr_sighash(
            &v.tx,
            v.index,
            &Prevouts::All(&v.prevouts),
            leaf.leaf_hash(),
            &leaf.keys()[0],
            TapSighashType::Default,
        )
        .unwrap();
        let pk = shrincs::PublicKey::from_bytes(mr_pk.to_bytes());
        let actual = shrincs::scheme::verify(
            sighash.as_byte_array(),
            &v.witness[0],
            b"bitcoin/tapscript",
            &pk,
        );
        assert_eq!(actual, v.is_valid, "{}", v.comment);
    }
}

#[test]
fn verify_p2mr_input_matches_the_node() {
    let vectors = load_vectors();
    let p2mr: Vec<_> = vectors
        .iter()
        .filter(|v| v.comment.starts_with("p2mr/"))
        .collect();
    assert_eq!(p2mr.len(), 10);

    let (mut valid, mut invalid) = (0usize, 0usize);
    for v in &p2mr {
        let mut tx = v.tx.clone();
        tx.input[v.index].witness = Witness::from_slice(&v.witness);
        let result = p2mr::verify_p2mr_input(&tx, v.index, &v.prevouts);
        if v.is_valid {
            let spend = result.unwrap_or_else(|e| panic!("{}: {e:?}", v.comment));
            assert_eq!(spend.signed, [true], "{}", v.comment);
            valid += 1;
        } else {
            let expected = match v.error.as_deref() {
                Some("Invalid SHRINCS signature") => VerifyError::InvalidShrincsSignature(0),
                _ => VerifyError::InvalidCommitment,
            };
            assert_eq!(result, Err(expected), "{}", v.comment);
            invalid += 1;
        }
    }
    assert_eq!((valid, invalid), (4, 6));
}

#[test]
fn wallet_descriptor_matches_standalone_script_pubkey() {
    let ecc_keypair = Keypair::from_seckey_slice(&Secp256k1::signing_only(), &[0x11; 32]).unwrap();
    let ecc_pk = ecc_keypair.x_only_public_key().0;
    let (_, shrincs_pk) = shrincs::scheme::keygen(&[0x22; 48], Structure::unbalanced(1)).unwrap();

    // Standalone construction: two depth-1 leaves in a TaprootBuilder, ECC leaf first.
    let mut ecc_leaf = ScriptBuf::new();
    ecc_leaf.push_slice(ecc_pk.serialize());
    ecc_leaf.push_opcode(OP_CHECKSIG);

    let mut shrincs_leaf = ScriptBuf::new();
    shrincs_leaf.push_slice(shrincs_pk.as_bytes());
    shrincs_leaf.push_opcode(p2mr::OP_CHECKSHRINCS);

    let root = TaprootBuilder::new()
        .add_leaf_with_ver(1, ecc_leaf, LeafVersion::TapScript)
        .unwrap()
        .add_leaf_with_ver(1, shrincs_leaf, LeafVersion::TapScript)
        .unwrap()
        .try_into_node_info()
        .unwrap()
        .node_hash();
    let standalone_spk = ScriptBuf::new_witness_program(
        &WitnessProgram::new(WitnessVersion::V2, root.as_byte_array()).unwrap(),
    );

    let desc_str = p2mr::wallet_descriptor(&ecc_pk, &shrincs_pk);
    let desc = Descriptor::<DescriptorPublicKey>::from_str(&desc_str)
        .unwrap()
        .at_derivation_index(0)
        .unwrap();
    assert_eq!(desc.script_pubkey(), standalone_spk);
    assert!(
        desc.address(Network::Regtest)
            .unwrap()
            .to_string()
            .starts_with("bcrt1z")
    );
}
