//! Watch-only P2MR wallet sync against SHRINCSnet over Electrum.
//!
//! SHRINCSnet is a signet with its own challenge. Every signet starts from the same genesis
//! block, so `Network::Signet` is all the wallet needs.
//!
//! Run against the default server (`ssl://hashcover.space:50002`) or override `P2MR_ELECTRUM_URL`:
//!
//! ```sh
//! cargo test --offline --test p2mr_electrum -- --ignored --nocapture
//! ```

#![allow(clippy::print_stdout)]

use bdk_electrum::{BdkElectrumClient, electrum_client};
use bdk_wallet::bitcoin::secp256k1::XOnlyPublicKey;
use bdk_wallet::bitcoin::{Amount, Network, Txid};
use bdk_wallet::chain::ChainPosition;
use bdk_wallet::p2mr;
use bdk_wallet::shrincs;
use bdk_wallet::{KeychainKind, Wallet};

const DEFAULT_ELECTRUM_URL: &str = "ssl://hashcover.space:50002";
const ECC_PK: &str = "5cb042c9c7b83656c14a7859f5278e105160f88e5824fe11c7d40b4a8159cff9";
const SHRINCS_PK: &str = "005a5c1d239df1cd07a1b77c7061760cc40dff3d22ca911ad06576531a936b2316a0cd3e479212ed2589ea7978f47851";
const EXPECTED_ADDRESS: &str = "tb1z3lflagl05cy8um95uhs7v4kwl3d22f8q9zzrfv6l54yd32whngzqzcyc9a";

const RECEIVE_TXID: &str = "d94af835ec973d8743ad27a53f600d613c0d2f1d82cca50c2f8bb40e46236ecc";
const SPEND_TXIDS: [&str; 2] = [
    "8af4e986035701c8602a53d72c2821ccb2c78c6b1d4714763978cfe8d90caa46",
    "7107ebdb9c01e2b9971a44bef2bda8f5b610ce942d92305c196f4aa5d02ef95c",
];

#[test]
#[ignore = "connects to SHRINCSnet Electrum server, see module docs"]
fn sync_a_live_shrincsnet_address() {
    let ecc: XOnlyPublicKey = ECC_PK.parse().unwrap();
    let shrincs: shrincs::PublicKey = SHRINCS_PK.parse().unwrap();
    let desc = p2mr::wallet_descriptor(&ecc, &shrincs);

    let mut wallet = Wallet::create_single(desc)
        .network(Network::Signet)
        .create_wallet_no_persist()
        .unwrap();

    let address = wallet.peek_address(KeychainKind::External, 0).address;
    assert_eq!(address.to_string(), EXPECTED_ADDRESS);
    println!("address: {address}");

    let url =
        std::env::var("P2MR_ELECTRUM_URL").unwrap_or_else(|_| DEFAULT_ELECTRUM_URL.to_owned());
    let client = BdkElectrumClient::new(electrum_client::Client::new(&url).unwrap());
    let update = client
        .full_scan(wallet.start_full_scan(), 1, 1, false)
        .unwrap();
    wallet.apply_update(update).unwrap();

    assert_eq!(wallet.balance().total(), Amount::ZERO);
    for (i, txid_str) in core::iter::once(RECEIVE_TXID)
        .chain(SPEND_TXIDS)
        .enumerate()
    {
        let txid: Txid = txid_str.parse().unwrap();
        let wtx = wallet.get_tx(txid).expect("expected transaction missing");
        let height = match wtx.chain_position {
            ChainPosition::Confirmed { anchor, .. } => anchor.block_id.height,
            ChainPosition::Unconfirmed { .. } => panic!("tx {txid} is not confirmed"),
        };
        assert_eq!(height, 1889, "unexpected height for {txid}");
        let (sent, received) = wallet.sent_and_received(&wtx.tx_node.tx);
        if i == 0 {
            assert!(received > Amount::ZERO && sent == Amount::ZERO);
        } else {
            assert!(sent > Amount::ZERO);
        }
        println!("txid={txid} height={height} sent={sent} received={received}");
    }
}
