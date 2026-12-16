//! End-to-end P2MR wallet test against a real hashcover regtest node.
//!
//! Run against a regtest `bitcoin-hashcover/bitcoin` node (`81b42da2ec`), in which P2MR is active
//! from height 1. The node must run with `-acceptnonstdtxn=1`: its default relay policy refuses
//! SHRINCS spends (`bad-witness-nonstandard`) although they are consensus-valid.
//!
//! ```sh
//! bitcoind -regtest -datadir=/some/dir -rpcport=28443 -rpcbind=127.0.0.1 \
//!     -rpcallowip=127.0.0.1 -listen=0 -fallbackfee=0.0001 -acceptnonstdtxn=1 -printtoconsole
//! ```
//!
//! Run the test:
//!
//! ```sh
//! P2MR_RPC_URL=http://127.0.0.1:28443 P2MR_RPC_COOKIE=/some/dir/regtest/.cookie \
//!     cargo test --offline --test p2mr_regtest -- --ignored --nocapture
//! ```

#![allow(clippy::print_stdout)]

use bdk_bitcoind_rpc::Emitter;
use bdk_bitcoind_rpc::bitcoincore_rpc::{Auth, Client, RpcApi};
use bdk_wallet::bitcoin::bip32::{DerivationPath, Xpriv};
use bdk_wallet::bitcoin::consensus::encode::serialize_hex;
use bdk_wallet::bitcoin::secp256k1::Secp256k1;
use bdk_wallet::bitcoin::{Address, Amount, FeeRate, Network, Psbt, Transaction, Witness};
use bdk_wallet::coin_selection::LargestFirstCoinSelection;
use bdk_wallet::p2mr::{self, P2mrSpend};
use bdk_wallet::rusqlite::Connection;
use bdk_wallet::serde_json::{self, Value};
use bdk_wallet::shrincs::{
    self, FileStateStore, KeyState, ShrincsSigner, SignatureKind, StateStore, Structure,
};
use bdk_wallet::{KeychainKind, PersistedWallet, Wallet};

static NODE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn rpc_client() -> Client {
    let url = std::env::var("P2MR_RPC_URL").expect("set P2MR_RPC_URL");
    let cookie = std::env::var("P2MR_RPC_COOKIE").expect("set P2MR_RPC_COOKIE");
    let base = Client::new(&url, Auth::CookieFile(cookie.clone().into())).unwrap();
    if !base
        .list_wallets()
        .unwrap()
        .iter()
        .any(|w| w == "p2mr-test")
        && base.load_wallet("p2mr-test").is_err()
    {
        base.create_wallet("p2mr-test", None, None, None, None)
            .unwrap();
    }
    let client = Client::new(
        &format!("{url}/wallet/p2mr-test"),
        Auth::CookieFile(cookie.into()),
    )
    .unwrap();
    let address = client.get_new_address(None, None).unwrap().assume_checked();
    if client.get_balance(None, None).unwrap() < Amount::from_btc(1.0).unwrap() {
        client.generate_to_address(101, &address).unwrap();
    }
    client
}

fn sync(wallet: &mut PersistedWallet<Connection>, db: &mut Connection, client: &Client) {
    let tip = wallet.latest_checkpoint();
    let mut emitter = Emitter::new(
        client,
        tip.clone(),
        tip.height(),
        core::iter::empty::<Transaction>(),
    );
    while let Some(event) = emitter.next_block().unwrap() {
        wallet
            .apply_block_connected_to(&event.block, event.block_height(), event.connected_to())
            .unwrap();
    }
    wallet.persist(db).unwrap();
}

fn mine(client: &Client) {
    let address = client.get_new_address(None, None).unwrap().assume_checked();
    client.generate_to_address(1, &address).unwrap();
}

fn build_spend_psbt(
    wallet: &mut Wallet,
    recipient: &Address,
    fee_rate: FeeRate,
    ecc_spend: bool,
    shrincs_sig_size: Option<usize>,
) -> Psbt {
    let mut builder = wallet.build_tx().coin_selection(LargestFirstCoinSelection);
    builder
        .add_recipient(recipient.script_pubkey(), Amount::from_sat(40_000))
        .fee_rate(fee_rate);
    if ecc_spend {
        builder.p2mr_ecc_spend();
    }
    if let Some(size) = shrincs_sig_size {
        builder.shrincs_signature_size(size);
    }
    let psbt = builder.finish().unwrap();
    assert_eq!(psbt.inputs.len(), 1);
    psbt
}

fn finalize_and_verify(wallet: &Wallet, psbt: &mut Psbt) -> (Transaction, Amount, P2mrSpend) {
    assert!(wallet.finalize_psbt(psbt).unwrap());
    let spend = p2mr::verify_finalized_psbt_input(psbt, 0).unwrap();
    let fee = psbt.fee().unwrap();
    let tx = psbt.clone().extract_tx().unwrap();
    (tx, fee, spend)
}

fn accept_broadcast_and_mine(
    wallet: &mut PersistedWallet<Connection>,
    db: &mut Connection,
    client: &Client,
    tx: &Transaction,
    fee: Amount,
    label: &str,
) {
    let accept = client.test_mempool_accept(&[tx]).unwrap();
    assert!(
        accept[0].allowed,
        "{label}: testmempoolaccept refused: {:?}",
        accept[0].reject_reason
    );
    let txid = client.send_raw_transaction(tx).unwrap();
    assert_eq!(txid, tx.compute_txid());
    mine(client);
    sync(wallet, db, client);
    assert!(wallet.get_tx(txid).unwrap().chain_position.is_confirmed());
    println!(
        "{label}: txid={txid} vsize={} weight={} fee={} sat",
        tx.vsize(),
        tx.weight(),
        fee.to_sat()
    );
}

fn generate_block(client: &Client, tx: &Transaction) -> Result<Value, String> {
    let coinbase = client.get_new_address(None, None).unwrap().assume_checked();
    client
        .call::<Value>(
            "generateblock",
            &[
                serde_json::json!(coinbase.to_string()),
                serde_json::json!([serialize_hex(tx)]),
            ],
        )
        .map_err(|e| e.to_string())
}

fn sorted_txs(
    wallet: &Wallet,
) -> Vec<(
    bdk_wallet::bitcoin::Txid,
    bdk_wallet::chain::ChainPosition<bdk_wallet::chain::ConfirmationBlockTime>,
)> {
    let mut txs: Vec<_> = wallet
        .transactions()
        .map(|wtx| (wtx.tx_node.txid, wtx.chain_position))
        .collect();
    txs.sort_by_key(|(txid, _)| *txid);
    txs
}

#[test]
#[ignore = "needs a hashcover regtest node with -acceptnonstdtxn=1, see module docs"]
fn hashcover_wallet_on_a_real_node() {
    let _node = NODE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let client = rpc_client();

    // Fixed 64-byte test seed; these BIP 32 paths are test choices only.
    let seed: [u8; 64] = core::array::from_fn(|i| (i as u8).wrapping_mul(37) ^ 0x5a);
    let secp = Secp256k1::new();
    let master = Xpriv::new_master(Network::Regtest, &seed).unwrap();
    let ecc_path: DerivationPath = "m/360'/1'/0'/0'".parse().unwrap();
    let shrincs_path: DerivationPath = "m/360'/1'/1'".parse().unwrap();
    let ecc_keypair = master
        .derive_priv(&secp, &ecc_path)
        .unwrap()
        .to_keypair(&secp);
    let (ecc_pk, _) = ecc_keypair.x_only_public_key();
    let shrincs_seed = shrincs::seed_from_xprv(&secp, &master, &shrincs_path).unwrap();
    let (shrincs_sk, shrincs_pk) =
        shrincs::scheme::keygen(&shrincs_seed, Structure::unbalanced(8)).unwrap();
    let desc = p2mr::wallet_descriptor(&ecc_pk, &shrincs_pk);

    // 1. Create, persist with rusqlite, drop, and reload.
    let db_dir = tempfile::tempdir().unwrap();
    let db_path = db_dir.path().join("wallet.sqlite");
    let address = {
        let mut db = Connection::open(&db_path).unwrap();
        let wallet = Wallet::create_single(desc.clone())
            .network(Network::Regtest)
            .create_wallet(&mut db)
            .unwrap();
        let addr = wallet.peek_address(KeychainKind::External, 0).address;
        assert!(addr.to_string().starts_with("bcrt1z"));
        addr
    };
    let mut db = Connection::open(&db_path).unwrap();
    let mut wallet = Wallet::load()
        .descriptor(KeychainKind::External, Some(desc.clone()))
        .check_network(Network::Regtest)
        .load_wallet(&mut db)
        .unwrap()
        .expect("wallet should load from sqlite");
    assert_eq!(
        wallet.peek_address(KeychainKind::External, 0).address,
        address
    );

    // 2. Fund with three 100,000-sat outputs, mine 1 block, sync with Emitter.
    for i in 0..3 {
        let txid = client
            .send_to_address(
                &address,
                Amount::from_sat(100_000),
                None,
                None,
                None,
                None,
                None,
                None,
            )
            .unwrap();
        let raw = client.get_raw_transaction(&txid, None).unwrap();
        let info: Value = client
            .call("gettransaction", &[serde_json::json!(txid.to_string())])
            .unwrap();
        let fee_sats = info["fee"]
            .as_f64()
            .map(|f| (-f * 100_000_000.0).round() as u64)
            .unwrap_or(0);
        println!(
            "funding {i}: txid={txid} vsize={} fee={fee_sats} sat",
            raw.vsize(),
        );
    }
    mine(&client);
    sync(&mut wallet, &mut db, &client);
    assert_eq!(wallet.balance().confirmed, Amount::from_sat(300_000));

    // 3. ECC spend at 2 sat/vB.
    let fee_rate = FeeRate::from_sat_per_vb(2).unwrap();
    let node_addr = client.get_new_address(None, None).unwrap().assume_checked();
    let mut ecc_psbt = build_spend_psbt(&mut wallet, &node_addr, fee_rate, true, None);
    let ecc_signed = p2mr::sign_ecc(&mut ecc_psbt, &ecc_keypair, &[0x11; 32]).unwrap();
    assert_eq!(ecc_signed.len(), 1);
    assert!(ecc_signed[0].shrincs.is_none());
    let (ecc_tx, ecc_fee, ecc_spend) = finalize_and_verify(&wallet, &mut ecc_psbt);
    assert_eq!(ecc_spend.signed, [true]);
    let min_fee = fee_rate.fee_wu(ecc_tx.weight()).unwrap();
    let one_vbyte = fee_rate.fee_vb(1).unwrap();
    assert!(
        ecc_fee >= min_fee && ecc_fee - min_fee <= one_vbyte,
        "ECC fee {ecc_fee} outside [{min_fee}, {}] (vsize={})",
        min_fee + one_vbyte,
        ecc_tx.vsize()
    );
    accept_broadcast_and_mine(&mut wallet, &mut db, &client, &ecc_tx, ecc_fee, "ecc spend");

    // 4. Stateful SHRINCS spend with FileStateStore, then verify counter advance and next leaf.
    let state_dir = tempfile::tempdir().unwrap();
    let mut store = FileStateStore::open(state_dir.path()).unwrap();
    store.register(&shrincs_pk).unwrap();
    let mut signer = ShrincsSigner::new(shrincs_sk.clone(), store);
    let sig_size = signer.max_next_signature_size(1).unwrap();
    let mut sf_psbt = build_spend_psbt(&mut wallet, &node_addr, fee_rate, false, Some(sig_size));
    let sf_signed = p2mr::sign_shrincs(&mut sf_psbt, &mut signer).unwrap();
    assert_eq!(sf_signed.len(), 1);
    let first_kind = sf_signed[0].shrincs.expect("SHRINCS kind");
    assert!(matches!(first_kind, SignatureKind::Stateful { .. }));
    let (sf_tx, sf_fee, sf_spend) = finalize_and_verify(&wallet, &mut sf_psbt);
    assert_eq!(sf_spend.shrincs_signatures, [(shrincs_pk, first_kind)]);
    accept_broadcast_and_mine(
        &mut wallet,
        &mut db,
        &client,
        &sf_tx,
        sf_fee,
        "stateful shrincs spend",
    );

    drop(signer);
    let store2 = FileStateStore::open(state_dir.path()).unwrap();
    assert_eq!(store2.state(&shrincs_pk).unwrap(), Some(KeyState::Next(1)));
    let mut signer2 = ShrincsSigner::new(shrincs_sk.clone(), store2);
    let sig_size2 = signer2.max_next_signature_size(1).unwrap();
    let mut sf_psbt2 = build_spend_psbt(&mut wallet, &node_addr, fee_rate, false, Some(sig_size2));
    let sf_signed2 = p2mr::sign_shrincs(&mut sf_psbt2, &mut signer2).unwrap();
    let second_kind = sf_signed2[0].shrincs.expect("second SHRINCS kind");
    assert!(matches!(second_kind, SignatureKind::Stateful { .. }));
    assert_ne!(second_kind, first_kind);

    // 5. Stateless SHRINCS spend (5,777-byte signature).
    let mut sl_signer = ShrincsSigner::stateless(shrincs_sk.clone());
    let mut sl_psbt = build_spend_psbt(&mut wallet, &node_addr, fee_rate, false, None);
    let sl_signed = p2mr::sign_shrincs(&mut sl_psbt, &mut sl_signer).unwrap();
    assert_eq!(sl_signed.len(), 1);
    assert_eq!(sl_signed[0].shrincs, Some(SignatureKind::Stateless));
    let (sl_tx, sl_fee, sl_spend) = finalize_and_verify(&wallet, &mut sl_psbt);
    assert_eq!(
        sl_spend.shrincs_signatures,
        [(shrincs_pk, SignatureKind::Stateless)]
    );
    assert_eq!(sl_tx.input[0].witness.nth(0).unwrap().len(), 5777);
    accept_broadcast_and_mine(
        &mut wallet,
        &mut db,
        &client,
        &sl_tx,
        sl_fee,
        "stateless shrincs spend",
    );

    // 6. Mutated SHRINCS signature is rejected by both consensus (generateblock) and mempool.
    let mut bad_signer = ShrincsSigner::stateless(shrincs_sk.clone());
    let mut bad_psbt = build_spend_psbt(&mut wallet, &node_addr, fee_rate, false, None);
    p2mr::sign_shrincs(&mut bad_psbt, &mut bad_signer).unwrap();
    assert!(wallet.finalize_psbt(&mut bad_psbt).unwrap());
    let mut bad_tx = bad_psbt.extract_tx().unwrap();
    let mut items = bad_tx.input[0].witness.to_vec();
    items[0][10] ^= 1;
    bad_tx.input[0].witness = Witness::from_slice(&items);

    let accept = client.test_mempool_accept(&[&bad_tx]).unwrap();
    assert!(!accept[0].allowed);
    let mempool_msg = accept[0]
        .reject_reason
        .clone()
        .expect("mempool reject reason");
    println!("mutated sig testmempoolaccept: {mempool_msg}");
    assert!(
        mempool_msg.contains("Invalid SHRINCS signature"),
        "unexpected mempool reject reason: {mempool_msg}"
    );

    let tip = client.get_best_block_hash().unwrap();
    let block_msg = generate_block(&client, &bad_tx)
        .expect_err("generateblock must reject a mutated SHRINCS signature");
    println!("mutated sig generateblock: {block_msg}");
    assert!(
        block_msg.contains("Invalid SHRINCS signature"),
        "unexpected generateblock error: {block_msg}"
    );
    assert_eq!(client.get_best_block_hash().unwrap(), tip);

    // 7. Reload the persisted wallet from disk and verify balance and tx list match.
    wallet.persist(&mut db).unwrap();
    let live_balance = wallet.balance();
    let live_txs = sorted_txs(&wallet);
    drop(wallet);
    drop(db);

    let mut db = Connection::open(&db_path).unwrap();
    let reloaded = Wallet::load()
        .descriptor(KeychainKind::External, Some(desc.clone()))
        .check_network(Network::Regtest)
        .load_wallet(&mut db)
        .unwrap()
        .expect("wallet should reload from sqlite");
    assert_eq!(reloaded.balance(), live_balance);
    assert_eq!(sorted_txs(&reloaded), live_txs);

    // 8. Restore the wallet from its descriptor and reconnect to the live signing store.
    let structure = shrincs_sk.structure();
    let r_dir = tempfile::tempdir().unwrap();
    let mut r_db = Connection::open(r_dir.path().join("restored.sqlite")).unwrap();
    let mut restored = Wallet::create_single(desc)
        .network(Network::Regtest)
        .create_wallet(&mut r_db)
        .unwrap();
    sync(&mut restored, &mut r_db, &client);
    assert_eq!(restored.balance(), live_balance);
    let on_chain = p2mr::highest_used_counter(&restored, &shrincs_pk, structure).unwrap();
    assert_eq!(on_chain, 0);
    let st = signer2.store().unwrap().state(&shrincs_pk).unwrap();
    assert_eq!(st, Some(KeyState::Next(2)));

    // The second signature was never broadcast. The chain cannot tell us which
    // counter is safe to use. Reopen the original store after the signer stops.
    drop(signer2);
    let r_store = FileStateStore::open(state_dir.path()).unwrap();
    assert_eq!(r_store.state(&shrincs_pk).unwrap(), Some(KeyState::Next(2)));
    let mut r_signer = ShrincsSigner::new(shrincs_sk, r_store);
    let r_sz = Some(r_signer.max_next_signature_size(1).unwrap());
    let mut r_psbt = build_spend_psbt(&mut restored, &node_addr, fee_rate, false, r_sz);
    let r_signed = p2mr::sign_shrincs(&mut r_psbt, &mut r_signer).unwrap();
    assert_eq!(r_signed.len(), 1);
    let r_kind = r_signed[0].shrincs.expect("restored SHRINCS kind");
    assert_eq!(shrincs::counter_of(structure, r_kind), Some(2));
    let (r_tx, r_fee, r_spend) = finalize_and_verify(&restored, &mut r_psbt);
    assert_eq!(r_spend.shrincs_signatures, [(shrincs_pk, r_kind)]);
    accept_broadcast_and_mine(&mut restored, &mut r_db, &client, &r_tx, r_fee, "restored");
    let hi = p2mr::highest_used_counter(&restored, &shrincs_pk, structure);
    assert_eq!(hi, Some(2));
}

#[test]
#[ignore = "needs a hashcover regtest node with -acceptnonstdtxn=1, see module docs"]
fn multi_address_wallet_on_a_real_node() {
    use std::collections::BTreeMap;

    use bdk_wallet::bitcoin::ScriptBuf;
    use bdk_wallet::bitcoin::bip32::Xpub;

    let _node = NODE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let client = rpc_client();
    let seed: [u8; 64] = core::array::from_fn(|i| (i as u8).wrapping_mul(41) ^ 0x3c);
    let secp = Secp256k1::new();
    let master = Xpriv::new_master(Network::Regtest, &seed).unwrap();
    let acct_path: DerivationPath = "m/360'/1'/0'".parse().unwrap();
    let acct_xpub = Xpub::from_priv(&secp, &master.derive_priv(&secp, &acct_path).unwrap());
    let account = format!("[{}/360'/1'/0']{acct_xpub}", master.fingerprint(&secp));

    let shrincs_seed = shrincs::seed_from_xprv(
        &secp,
        &master,
        &"m/360'/1'/1'".parse::<DerivationPath>().unwrap(),
    )
    .unwrap();
    let structure = Structure::unbalanced(4);
    let (shrincs_sk, shrincs_pk) = shrincs::scheme::keygen(&shrincs_seed, structure).unwrap();
    let (receive, change) = p2mr::wallet_descriptors(&account, &shrincs_pk);

    let db_dir = tempfile::tempdir().unwrap();
    let db_path = db_dir.path().join("multi.sqlite");
    let mut db = Connection::open(&db_path).unwrap();
    let mut wallet = Wallet::create(receive.clone(), change.clone())
        .network(Network::Regtest)
        .create_wallet(&mut db)
        .unwrap();
    sync(&mut wallet, &mut db, &client);

    let mut fund_txids = Vec::new();
    let mut prev_addr = None;
    for idx in 0u32..3 {
        let info = wallet.reveal_next_address(KeychainKind::External);
        assert_eq!(info.index, idx);
        assert!(info.address.to_string().starts_with("bcrt1z"));
        assert_ne!(prev_addr.as_ref(), Some(&info.address));
        prev_addr = Some(info.address.clone());
        let txid = client
            .send_to_address(
                &info.address,
                Amount::from_sat(200_000),
                None,
                None,
                None,
                None,
                None,
                None,
            )
            .unwrap();
        fund_txids.push(txid);
    }
    mine(&client);
    sync(&mut wallet, &mut db, &client);
    assert_eq!(wallet.balance().confirmed, Amount::from_sat(600_000));
    for (idx, txid) in fund_txids.iter().enumerate() {
        let wtx = wallet.get_tx(*txid).unwrap();
        let info: Value = client
            .call("gettransaction", &[serde_json::json!(txid.to_string())])
            .unwrap();
        let fee_sat = info["fee"]
            .as_f64()
            .map(|f| (-f * 100_000_000.0).round() as u64)
            .unwrap_or(0);
        println!(
            "fund #{idx}: txid={txid} vsize={} fee={fee_sat} sat",
            wtx.tx_node.tx.vsize()
        );
    }

    let node_addr = client.get_new_address(None, None).unwrap().assume_checked();
    let fee_rate = FeeRate::from_sat_per_vb(10).unwrap();

    // ECC payment requiring two of the three received coins, change to a new change address.
    let mut ecc_b = wallet.build_tx();
    ecc_b
        .add_recipient(node_addr.script_pubkey(), Amount::from_sat(300_000))
        .p2mr_ecc_spend()
        .fee_rate(fee_rate);
    let mut ecc_psbt = ecc_b.finish().unwrap();
    assert!(ecc_psbt.inputs.len() >= 2);
    let ecc_signed = p2mr::sign_ecc_xpriv(&mut ecc_psbt, &master, &[1; 32]).unwrap();
    assert_eq!(ecc_signed.len(), ecc_psbt.inputs.len());
    assert!(wallet.finalize_psbt(&mut ecc_psbt).unwrap());
    for i in 0..ecc_psbt.inputs.len() {
        assert!(p2mr::verify_finalized_psbt_input(&ecc_psbt, i).is_ok());
    }
    let ecc_fee = ecc_psbt.fee().unwrap();
    let ecc_tx = ecc_psbt.extract_tx().unwrap();
    let change_spk = ecc_tx
        .output
        .iter()
        .find(|o| o.script_pubkey != node_addr.script_pubkey())
        .map(|o| o.script_pubkey.clone())
        .expect("change output");
    assert_eq!(
        change_spk,
        wallet
            .peek_address(KeychainKind::Internal, 0)
            .script_pubkey()
    );
    accept_broadcast_and_mine(
        &mut wallet,
        &mut db,
        &client,
        &ecc_tx,
        ecc_fee,
        "multi-address ecc spend",
    );

    // Stateful SHRINCS payment, mined.
    let state_dir = tempfile::tempdir().unwrap();
    let mut store = FileStateStore::open(state_dir.path()).unwrap();
    store.register(&shrincs_pk).unwrap();
    let mut signer = ShrincsSigner::new(shrincs_sk, store);
    let sh_sz = signer.max_next_signature_size(1).unwrap();
    let mut sh_b = wallet.build_tx();
    sh_b.add_recipient(node_addr.script_pubkey(), Amount::from_sat(50_000))
        .shrincs_signature_size(sh_sz)
        .fee_rate(fee_rate);
    let mut sh_psbt = sh_b.finish().unwrap();
    assert_eq!(sh_psbt.inputs.len(), 1);
    let sh_signed = p2mr::sign_shrincs(&mut sh_psbt, &mut signer).unwrap();
    assert_eq!(sh_signed.len(), 1);
    assert!(matches!(
        sh_signed[0].shrincs,
        Some(SignatureKind::Stateful { .. })
    ));
    let (sh_tx, sh_fee, _) = finalize_and_verify(&wallet, &mut sh_psbt);
    accept_broadcast_and_mine(
        &mut wallet,
        &mut db,
        &client,
        &sh_tx,
        sh_fee,
        "multi-address stateful shrincs spend",
    );
    assert_eq!(
        p2mr::highest_used_counter(&wallet, &shrincs_pk, structure),
        Some(0)
    );

    // Every wallet output script across every transaction was paid at most once.
    let mut spk_counts: BTreeMap<ScriptBuf, usize> = BTreeMap::new();
    for wtx in wallet.transactions() {
        for out in &wtx.tx_node.tx.output {
            if wallet.is_mine(out.script_pubkey.clone()) {
                *spk_counts.entry(out.script_pubkey.clone()).or_default() += 1;
            }
        }
    }
    assert!(spk_counts.len() >= 4);
    for (spk, count) in &spk_counts {
        assert_eq!(*count, 1, "script {spk} paid {count} times");
    }

    // Reload persisted wallet and verify balance and transactions match.
    wallet.persist(&mut db).unwrap();
    let live_balance = wallet.balance();
    let live_txs = sorted_txs(&wallet);
    drop(wallet);
    drop(db);

    let mut db = Connection::open(&db_path).unwrap();
    let reloaded = Wallet::load()
        .descriptor(KeychainKind::External, Some(receive))
        .descriptor(KeychainKind::Internal, Some(change))
        .check_network(Network::Regtest)
        .load_wallet(&mut db)
        .unwrap()
        .expect("multi-address wallet should reload from sqlite");
    assert_eq!(reloaded.balance(), live_balance);
    assert_eq!(sorted_txs(&reloaded), live_txs);
}
