//! Crash recovery on opening (D3074, D3095): a document host that opens a document whose last opening crashed in
//! a lock session makes the saved session's result and releases the crashed opening's claims, before any window is
//! served, and takes it off the list of openings not closed cleanly.

use claudia_core::replication::{LockEntry, LockKind};
use claudia_server::host::MadeHere;

use super::device::{Device, Event};

const DOG: &str = "The quick brown fox jumps over the lazy dog";

/// Must not break: E18.2. The key risk of crash recovery: what Ana typed before her device was killed is lost, or her
/// crashed opening's claim refuses her own typing after the restart. Her device is killed in a lock session, within
/// the idle time, and started again: the session's result is made and its claim released at once, for Ben too, and
/// her next letter in the same words is made.
#[test]
fn must_not_break_a_session_left_by_a_kill_is_made_and_released_on_opening() {
    let mut ana = Device::new("recovered", &[DOG]);
    let window = ana.attach();
    let brown = ana.after("brown");
    ana.type_after(window, Some(brown), " red");
    ana.kill();
    let made = ana.start_again();
    assert!(
        matches!(made.as_slice(), [Event::Made(MadeHere::Step(_)), Event::Made(MadeHere::Lock(release))]
            if matches!(release.kind, LockKind::Release { .. })),
        "the result, then its release: {made:?}"
    );
    assert_eq!(ana.ben_text(), "The quick brown red fox jumps over the lazy dog");
    assert_eq!(ana.ben_claims(), [], "the crashed opening's claim is released at Ben's");
    let (window, shown) = ana.attach_shown();
    let shown: String = shown.paragraphs[0]
        .chunks
        .iter()
        .map(|chunk| chunk.text.as_str())
        .collect();
    assert_eq!(
        shown, "The quick brown red fox jumps over the lazy dog",
        "the window is shown the result"
    );
    let red = ana.after("red");
    ana.type_after(window, Some(red), "dish");
    assert_eq!(
        ana.not_closed_cleanly(),
        [ana.opening()],
        "only the running opening is listed"
    );
    ana.close();
    assert_eq!(
        ana.recovered_text(),
        "The quick brown reddish fox jumps over the lazy dog"
    );
}

#[test]
fn an_opening_that_closed_cleanly_recovers_nothing() {
    let mut ana = Device::new("clean", &[DOG]);
    let window = ana.attach();
    let brown = ana.after("brown");
    ana.type_after(window, Some(brown), " red");
    ana.close();
    assert_eq!(ana.start_again(), [], "nothing is left to recover");
}

/// A saved session this version cannot read, as one an older version left (D3095): the document opens all the same,
/// the session stays saved for a version that reads it, and the crashed opening stays on the list.
#[test]
fn a_saved_session_of_another_format_stays_and_the_document_opens() {
    let mut ana = Device::new("older-format", &[DOG]);
    let window = ana.attach();
    let brown = ana.after("brown");
    ana.type_after(window, Some(brown), " red");
    ana.kill();
    let crashed = ana.not_closed_cleanly();
    // Format 1, older than the kernel's: refused as `UnsealError::OlderFormat`.
    ana.save_session(&[1]);
    assert_eq!(ana.start_again(), [], "nothing is made");
    assert!(!ana.host().store_failed(), "the document opens");
    let (_, shown) = ana.attach_shown();
    let shown: String = shown.paragraphs[0]
        .chunks
        .iter()
        .map(|chunk| chunk.text.as_str())
        .collect();
    assert_eq!(shown, DOG);
    assert_eq!(ana.not_closed_cleanly(), [crashed, vec![ana.opening()]].concat());
    ana.kill();
    assert_eq!(ana.saved_session(), Some(vec![1]), "the session stays saved");
}

/// Typing that nobody can read any more, as when Ana got a new code instead of a password she forgot, is given up: kept, it would hold her words for
/// everybody else for good.
#[test]
fn unfinished_typing_that_cannot_be_read_is_given_up_and_its_claim_released() {
    let mut ana = Device::new("unreadable", &[DOG]);
    let window = ana.attach();
    let brown = ana.after("brown");
    ana.type_after(window, Some(brown), " red");
    ana.kill();
    ana.save_session(&[claudia_core::storage::SESSION_FORMAT, 0xff]);
    let made = ana.start_again();
    assert!(
        matches!(
            made[..],
            [Event::Made(MadeHere::Lock(LockEntry {
                kind: LockKind::Release { .. },
                ..
            }))]
        ),
        "{made:?}"
    );
    assert_eq!(ana.not_closed_cleanly(), [ana.opening()]);
    ana.kill();
    assert_eq!(ana.saved_session(), None);
}

/// Must not break: E18.13. The key risk of a backup put back: a claim of Ana's that the file no longer has comes back from
/// Ben's device, and would hold her own words for good, as no opening ends it any more (D3227).
#[test]
fn must_not_break_a_claim_that_comes_back_after_a_backup_was_put_back_is_released() {
    let mut ana = Device::new("claim-back", &[DOG]);
    let backup = std::fs::read(ana.file()).unwrap();
    let window = ana.attach();
    let brown = ana.after("brown");
    ana.type_after(window, Some(brown), " red");
    let claims: Vec<LockEntry> = ana.ben.lock_entries().into_iter().cloned().collect();
    assert_eq!(claims.len(), 1);
    ana.kill();
    std::fs::write(ana.file(), backup).unwrap();
    assert_eq!(ana.start_again(), [], "what was typed after the backup is in no step");
    let (_, shown) = ana.attach_shown();
    let shown: String = shown.paragraphs[0]
        .chunks
        .iter()
        .map(|chunk| chunk.text.as_str())
        .collect();
    assert_eq!(shown, DOG);
    let events = ana.receive_lock(&claims[0]);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Made(MadeHere::Lock(release))
            if release.kind == LockKind::Release { claim: claims[0].id })),
        "{events:?}"
    );
    assert_eq!(ana.ben_claims(), [], "released at Ben's too");
    // Once: what is released already is left alone.
    assert_eq!(ana.receive_lock(&claims[0]), []);
}

/// Must not break: E18.13. What says that an opening crashed is gone, as it goes when a document's file is taken away and
/// comes again: the claim the crashed one left in the file is released all the same as the document opens.
#[test]
fn must_not_break_a_claim_of_an_opening_no_list_knows_is_released_on_opening() {
    let mut ana = Device::new("claim-unlisted", &[DOG]);
    let window = ana.attach();
    let brown = ana.after("brown");
    ana.type_after(window, Some(brown), " red");
    let claim = ana.ben.lock_entries()[0].id;
    ana.kill();
    ana.forget_the_crash();
    let made = ana.start_again();
    assert!(
        made.iter()
            .any(|event| matches!(event, Event::Made(MadeHere::Lock(release))
            if release.kind == LockKind::Release { claim })),
        "{made:?}"
    );
    assert_eq!(ana.ben_claims(), []);
}

/// A claim of somebody else's is theirs to release, whichever opening made it.
#[test]
fn a_claim_of_another_author_is_not_released() {
    let mut ana = Device::new("claim-other", &[DOG]);
    let window = ana.attach();
    let brown = ana.after("brown");
    ana.type_after(window, Some(brown), " red");
    let mut claim = ana.ben.lock_entries()[0].clone();
    ana.kill();
    let mut other = Device::new("claim-other-here", &[DOG]);
    claim.author = claudia_core::replication::AuthorId(claim.author.0 ^ 1);
    let events = other.receive_lock(&claim);
    assert!(
        !events.iter().any(|event| matches!(event, Event::Made(_))),
        "{events:?}"
    );
}
