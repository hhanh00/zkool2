//! What the Ledger app shows and answers for a voting delegation (#1817).
//!
//! The delegation comes from the voting crate's own pipeline, in Ledger
//! review mode, and goes to the emulator through zkool's PCZT framing. It is
//! never broadcast: it spends a synthetic 1-zatoshi note, pays 1 zatoshi to
//! the voting hotkey, and has no anchor.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use halo2_proofs::pasta::{group::Group as _, group::GroupEncoding as _, pallas};
use orchard::{
    keys::Scope,
    note::{AssetBase, ExtractedNoteCommitment, NoteVersion, RandomSeed, Rho},
    primitives::redpallas::{Signature, SpendAuth, VerificationKey},
    value::NoteValue,
    Note,
};
use pczt::{roles::updater::Updater, Pczt};
use zcash_keys::keys::{UnifiedFullViewingKey, UnifiedSpendingKey};
use zcash_voting::{
    delegate::{DelegationLwdInputs, KeystoneSigningRequest, LightwalletdBranchIdProvider},
    delegation_pipeline::{
        DelegationAccountIdentity, DelegationNote, DelegationNoteSource, DelegationPipeline,
    },
    prelude::{BundlePolicy, VotingDb, VotingHotkey},
    types::{NoteInfo, VotingError, WitnessData},
    VotingRoundParams,
};

use super::official_sign::{
    frame_header, frame_shielded_bundle, send_command, sign_one, INS_PCZT_HEADER,
    INS_PCZT_IRONWOOD_ACTION, INS_PCZT_ORCHARD_ACTION, INS_PCZT_SIGN_IRONWOOD,
    INS_PCZT_TRANSPARENT_INPUT, INS_PCZT_TRANSPARENT_OUTPUT,
};
use super::tests::{press_both, press_right, screen_text, wait_until_ready};
use super::transport::LEDGER_ZEMU;
use super::*;

const EMULATOR_SEED: &str = "display accident enable raw glimpse engine know fog bubble price bunker minimum entry tuna joy motor rate tennis evolve october verb jelly indoor dance";
const COIN_TYPE: u32 = 133;
const SNAPSHOT_HEIGHT: u32 = 3_500_000;
const WEIGHT: u64 = 125_000_000;
const WEIGHT_TEXT: &str = "Amount: 1.25000000 ZEC.";

/// Output extension tag for the receivers of the address the user entered.
const TAG_USER_ADDRESS: u8 = 0x02;

// Packets of the single Ironwood action, in the order of docs/PCZT_APDU.md:
// count, spend, derivation, cmx + epk, enc_ciphertext, out_ciphertext,
// output metadata, trailer.
const SPEND_PACKET: usize = 1;
const RK_OFFSET: usize = 64;
const ENC_CIPHERTEXT_PACKET: usize = 4;

struct OneNote(DelegationNote);

impl DelegationNoteSource for OneNote {
    fn notes_and_witnesses(&self, _: u64) -> Result<Vec<DelegationNote>, VotingError> {
        Ok(vec![self.0.clone()])
    }
}

fn emulator_ufvk() -> UnifiedFullViewingKey {
    let seed = EMULATOR_SEED.parse::<bip39::Mnemonic>().unwrap().to_seed("");
    UnifiedSpendingKey::from_seed(&Network::Main, &seed, zip32::AccountId::ZERO)
        .unwrap()
        .to_unified_full_viewing_key()
}

/// A note of the account, alone in the snapshot's tree.
fn voting_note(ufvk: &UnifiedFullViewingKey) -> DelegationNote {
    use incrementalmerkletree::Hashable as _;
    use orchard::tree::{MerkleHashOrchard, MerklePath};

    let rho = Rho::from_bytes(&[9; 32]).unwrap();
    let note = Note::from_parts(
        ufvk.orchard().unwrap().address_at(0u32, Scope::External),
        NoteValue::from_raw(WEIGHT),
        AssetBase::zatoshi(),
        rho,
        RandomSeed::from_bytes([7; 32], &rho).unwrap(),
        NoteVersion::V3,
    )
    .unwrap();
    let auth_path: [MerkleHashOrchard; 32] =
        std::array::from_fn(|level| MerkleHashOrchard::empty_root((level as u8).into()));
    let root = MerklePath::from_parts(0, auth_path).root(ExtractedNoteCommitment::from(note.commitment()));
    let info = NoteInfo::from_orchard_note(&note, 0, Scope::External, ufvk, &Network::Main).unwrap();
    let witness = WitnessData {
        note_commitment: info.commitment.clone(),
        position: 0,
        root: root.to_bytes().to_vec(),
        auth_path: auth_path.iter().map(|hash| hash.to_bytes().to_vec()).collect(),
    };
    DelegationNote { info, witness }
}

/// The request the voting crate gives an external signer.
fn delegation_request(round_name: &str) -> (KeystoneSigningRequest, VotingHotkey) {
    let network = zcash_voting::Network::Mainnet;
    let ufvk = emulator_ufvk();
    let note = voting_note(&ufvk);
    let hotkey = zcash_voting::prelude::generate_random_voting_hotkey(network).unwrap();
    let db = VotingDb::open_in_memory().unwrap();
    db.set_wallet_id("ledger-delegation");
    let lwd = DelegationLwdInputs {
        network,
        round_params: VotingRoundParams {
            vote_round_id: "01".repeat(32),
            snapshot_height: SNAPSHOT_HEIGHT.into(),
            ea_pk: pallas::Point::generator().to_bytes().to_vec(),
            nc_root: note.witness.root.clone(),
            nullifier_imt_root: vec![3; 32],
        },
        resolved_round_name: round_name.to_string(),
        anchor_tree_state_bytes: vec![],
        branch_id_provider: LightwalletdBranchIdProvider::resolved(
            zcash_protocol::consensus::BranchId::Nu6_3.into(),
        ),
    };
    let identity = DelegationAccountIdentity {
        fvk_bytes: ufvk.orchard().unwrap().to_bytes().to_vec(),
        seed_fingerprint: [5; 32],
        account_index: 0,
    };
    let request = DelegationPipeline::new(
        Arc::new(db),
        OneNote(note),
        lwd,
        identity,
        Some(hotkey.clone()),
        BundlePolicy::default(),
        None,
    )
    .unwrap()
    .with_ledger_output_review()
    .keystone_request(0)
    .unwrap();
    (request, hotkey)
}

fn hotkey_address(hotkey: &VotingHotkey) -> String {
    let address =
        orchard::Address::from_raw_address_bytes(hotkey.raw_orchard_address()).unwrap();
    zcash_keys::address::UnifiedAddress::from_receivers(Some(address), None, None, None, None)
        .unwrap()
        .encode(&Network::Main)
}

struct Packets {
    header: Vec<u8>,
    ironwood: Vec<Vec<u8>>,
}

fn frame(request: &KeystoneSigningRequest, placeholder: [u8; 32]) -> Packets {
    let pczt = Pczt::parse(&request.redacted_pczt_bytes).unwrap();
    let header = frame_header(&pczt, COIN_TYPE).unwrap();
    assert!(pczt.transparent().inputs().is_empty() && pczt.transparent().outputs().is_empty());
    assert!(pczt.orchard().actions().is_empty());

    let mut refused = None;
    let mut framed = None;
    Updater::new(pczt)
        .unwrap()
        .update_ironwood_with(|u| {
            let frame = |anchor| frame_shielded_bundle(u.bundle(), COIN_TYPE, 0, None, true, anchor);
            refused = Some(frame(None).map(|_| ()));
            framed = Some(frame(Some(placeholder)));
            Ok(())
        })
        .unwrap();
    // A payment, which gives no placeholder, still cannot go without an anchor.
    let refused = refused.unwrap().unwrap_err().to_string();
    assert!(refused.contains("no anchor"), "{refused}");
    let (ironwood, displayed) = framed.unwrap().unwrap();
    assert_eq!(displayed, 1);
    Packets { header, ironwood }
}

#[derive(Clone, Copy, PartialEq)]
enum Answer {
    Approve,
    RejectWarning,
    RejectReview,
}

/// Page through what the device shows, answer it, and return the pages. There
/// are none if the device answers (`answered`) without showing anything.
fn review(answer: Answer, answered: &AtomicBool) -> Vec<String> {
    // Lines are joined by a space, on top of the one some of them end with.
    let screen_text = || screen_text().split_whitespace().collect::<Vec<_>>().join(" ");
    let home = |text: &str| text.to_lowercase().contains("app is ready");
    let next_screen = |previous: &str| {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let text = screen_text();
            if !text.is_empty() && text != previous {
                // Let a screen that is still being drawn finish.
                std::thread::sleep(Duration::from_millis(50));
                return screen_text();
            }
            assert!(Instant::now() < deadline, "the device stays on {previous:?}");
            std::thread::sleep(Duration::from_millis(30));
        }
    };

    let mut pages: Vec<String> = vec![];
    let mut text = screen_text();
    while home(&text) {
        if answered.load(Ordering::Relaxed) {
            return pages;
        }
        std::thread::sleep(Duration::from_millis(30));
        text = screen_text();
    }
    let mut warning = false;
    while !home(&text) {
        warning |= text.contains("Address cannot be checked");
        pages.push(text.clone());
        let accept = match answer {
            Answer::Approve => text.contains("Sign transaction"),
            Answer::RejectReview => !warning && text.contains("Reject transaction"),
            Answer::RejectWarning => text.contains("Reject transaction"),
        };
        if warning && answer != Answer::RejectWarning && text == "Continue" {
            warning = false;
            press_both();
        } else if accept || text.contains("Close") {
            press_both();
        } else {
            press_right();
        }
        text = next_screen(&text);
    }
    pages
}

struct Outcome {
    result: anyhow::Result<[u8; 64]>,
    pages: Vec<String>,
}

/// Send a delegation, answer the review, and ask for the signature.
async fn run(packets: Packets, action_index: u32, answer: Answer) -> Outcome {
    let ledger = LEDGER_ZEMU.lock().await.clone().unwrap();
    assert!(wait_until_ready(Duration::from_secs(30)), "the app is not on its home screen");

    let answered = Arc::new(AtomicBool::new(false));
    let reviewer = std::thread::spawn({
        let answered = answered.clone();
        move || review(answer, &answered)
    });
    let result = tokio::time::timeout(Duration::from_secs(150), async {
        let empty = || vec![vec![0u8]];
        send_command(&ledger, INS_PCZT_HEADER, vec![packets.header], false).await?;
        send_command(&ledger, INS_PCZT_TRANSPARENT_INPUT, empty(), false).await?;
        send_command(&ledger, INS_PCZT_TRANSPARENT_OUTPUT, empty(), false).await?;
        send_command(&ledger, INS_PCZT_ORCHARD_ACTION, empty(), false).await?;
        send_command(&ledger, INS_PCZT_IRONWOOD_ACTION, packets.ironwood, true).await?;
        sign_one(&ledger, INS_PCZT_SIGN_IRONWOOD, action_index).await
    })
    .await
    .expect("timeout waiting for the device");
    answered.store(true, Ordering::Relaxed);
    Outcome { result, pages: reviewer.join().unwrap() }
}

/// The status word the device ended the session with.
fn status(outcome: &Outcome) -> String {
    match &outcome.result {
        Ok(_) => "9000".to_string(),
        Err(error) => match error.downcast_ref::<LedgerError>() {
            Some(LedgerError::Execute(code, ins)) => format!("{code:04x} on {ins:#04x}"),
            // `send_command` and `sign_one` give this status its own message.
            _ if error.to_string().contains("refused on the Ledger device") => "6985".to_string(),
            _ => panic!("unexpected failure: {error:#}"),
        },
    }
}

fn print(case: &str, outcome: &Outcome) {
    println!("== {case}: {}", status(outcome));
    for page in &outcome.pages {
        println!("   | {page}");
    }
}

fn squeeze(text: &str) -> String {
    text.split_whitespace().collect()
}

/// Everything the pages show, without spaces: the device breaks a long value
/// over lines and pages, each headed by a shortened label and `(page/pages)`.
fn shown(outcome: &Outcome) -> String {
    outcome
        .pages
        .iter()
        .map(|page| match page.split_once(") ") {
            Some((label, value)) if label.starts_with("Output...") => squeeze(value),
            _ => squeeze(page),
        })
        .collect()
}

/// Needs no emulator: `frame` checks that the anchor is only optional for a
/// caller that gives a placeholder.
#[test]
fn a_delegation_is_framed_with_a_placeholder_anchor() {
    let (request, _) = delegation_request("Lockbox disbursement");
    assert!(request.display_memo.ends_with(WEIGHT_TEXT), "{}", request.display_memo);
    let packets = frame(&request, [7; 32]);
    // Flags, zero value balance, then the placeholder.
    let trailer = packets.ironwood.last().unwrap();
    assert_eq!(trailer[1..10], [0; 9]);
    assert_eq!(trailer[10..], [7; 32]);
}

/// Reviews and signs voting delegations on the emulator, and checks what the
/// device shows and how it refuses.
///
/// Needs app 3.12.0 on an emulated Nano S+, seeded with EMULATOR_SEED:
/// `cargo test --features zemu -- --ignored --nocapture ledger_voting_delegation`
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn ledger_voting_delegation() {
    let names = [
        ("normal name", "Lockbox disbursement".to_string()),
        ("long name", "A long round name ".repeat(40)),
        ("non-ASCII name", "投票 – été".to_string()),
    ];
    for (case, name) in &names {
        for user_address in [false, true] {
            let (request, hotkey) = delegation_request(name);
            // The app takes any anchor: the v6 sighash does not cover it.
            let mut packets = frame(&request, if user_address { [0; 32] } else { [7; 32] });
            if user_address {
                add_user_address(&mut packets);
            }
            let outcome = run(packets, request.action_index, Answer::Approve).await;
            print(&format!("{case}, user address {user_address}"), &outcome);

            let has = |page: &str| outcome.pages.iter().any(|p| p == page);
            assert!(has("Review transaction to send ZEC"));
            assert!(has("Output #1 amount 0.00000001 ZEC"));
            assert!(has("Fees 0.00000000 ZEC"));
            assert!(has("Expiry height Never expires"));
            // Without the user address, the app warns before the review.
            assert_eq!(has("Address cannot be checked for 1 output(s)"), !user_address);
            let shown = shown(&outcome);
            assert!(shown.contains(&hotkey_address(&hotkey)));
            // The memo is shown in full, and ends with the voting weight.
            assert!(request.display_memo.ends_with(WEIGHT_TEXT));
            assert!(shown.contains(&squeeze(&request.display_memo)));

            let rk: [u8; 32] = request.rk.clone().try_into().unwrap();
            VerificationKey::<SpendAuth>::try_from(rk)
                .unwrap()
                .verify(&request.pczt_sighash, &Signature::from(outcome.result.unwrap()))
                .expect("the device signature does not verify");
        }
    }

    let (request, _) = delegation_request("Lockbox disbursement");
    for (case, answer) in [
        ("rejected at the address warning", Answer::RejectWarning),
        ("rejected at the review", Answer::RejectReview),
    ] {
        let outcome = run(frame(&request, [0; 32]), request.action_index, answer).await;
        print(case, &outcome);
        assert_eq!(status(&outcome), "6985");
    }

    let mut corrupted = frame(&request, [0; 32]);
    corrupted.ironwood[ENC_CIPHERTEXT_PACKET][100] ^= 1;
    let outcome = run(corrupted, request.action_index, Answer::Approve).await;
    print("corrupted output", &outcome);
    // The same status as a refusal by the user: only the screen differs.
    assert_eq!(outcome.pages[0], "Transaction cannot be verified");
    assert_eq!(status(&outcome), "6985");

    let (other, _) = delegation_request("Lockbox disbursement");
    let mut wrong_rk = frame(&request, [0; 32]);
    wrong_rk.ironwood[SPEND_PACKET][RK_OFFSET..RK_OFFSET + 32].copy_from_slice(&other.rk);
    let outcome = run(wrong_rk, request.action_index, Answer::Approve).await;
    print("wrong randomized key", &outcome);
    assert!(outcome.pages.is_empty());
    assert_eq!(status(&outcome), "6a80 on 0x58");
}

/// Say that the user entered the hotkey address as the device shows it: the
/// extension goes at the end of the output metadata, before the trailer.
fn add_user_address(packets: &mut Packets) {
    let metadata = packets.ironwood.len() - 2;
    assert_eq!(packets.ironwood[metadata].len(), 116);
    packets.ironwood[metadata].extend([TAG_USER_ADDRESS, 0]);
}
