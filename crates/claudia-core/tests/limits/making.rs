//! A step or lock entry over a limit of D3163 is never made: the kernel refuses it where it would be made, with the
//! numbers other devices refuse it with, so that no step stalls its opening for good. A refused one did not happen:
//! the replica stays as it was, and the next one takes its counter.

use claudia_core::replication::{
    AllowAll, Branch, DotRange, EndError, MakeError, OpeningId, Primitives, RecoverError, Replica, Step, UndoError,
    VersionVector,
};
use claudia_core::storage::{OverLimit, PARENTS_LIMIT, SEALED_LIMIT, SealedStep, Store};

use super::{ANA, AUTHOR, document, dot, text, typing, words};

/// Ana's replica of the test document after `heads` steps made at once in as many other openings, each after the
/// creating step: her next step names them all as parents.
fn after_heads(heads: usize) -> Replica {
    let mut ana = document::replica(ANA);
    receive_heads(&mut ana, heads);
    assert_eq!(ana.history().heads().len(), heads);
    ana
}

/// `replica` receives `heads` steps made at once in as many other openings, each after the creating step only.
#[expect(
    clippy::unwrap_used,
    reason = "a helper of the tests, where a step not taken in is the failure wanted"
)]
pub(crate) fn receive_heads(replica: &mut Replica, heads: usize) {
    let creating = document::creating_step().id;
    for number in 0..heads {
        let opening = OpeningId::from_random((0x1_0000 + u64::try_from(number).unwrap()).into());
        let step = Step {
            id: dot(opening, 1),
            author: AUTHOR,
            time: 0,
            parents: vec![creating],
            branch: creating,
            undoes: None,
            lamport: 2,
            payload: Primitives::default(),
        };
        replica.receive(step, &AllowAll).unwrap();
    }
}

/// The text of `characters` letters.
fn letters(characters: usize) -> String {
    "x".repeat(characters)
}

/// How many bytes sealing a step adds to the text it types at the head of the text, near the limit.
#[expect(
    clippy::unwrap_used,
    reason = "a helper of the tests, where a step not made is the failure wanted"
)]
fn sealing_adds() -> usize {
    let mut probe = document::replica(ANA);
    let typed = SEALED_LIMIT - 128;
    let step = probe.make(AUTHOR, 0, typing(None, &letters(typed)), &AllowAll).unwrap();
    SealedStep::seal(step).bytes.len() - typed
}

#[test]
fn a_step_after_as_many_heads_as_the_limit_is_made() {
    let mut ana = after_heads(PARENTS_LIMIT);
    let step = ana.make(AUTHOR, 0, Primitives::default(), &AllowAll).unwrap();
    assert_eq!(step.parents.len(), PARENTS_LIMIT);
}

#[test]
fn a_step_after_more_heads_than_the_limit_is_never_made() {
    let mut ana = after_heads(PARENTS_LIMIT + 1);
    let stored = ana.store().missing_from(&VersionVector::default()).unwrap().len();

    let made = ana.make(AUTHOR, 0, Primitives::default(), &AllowAll).map(|_| ());

    assert_eq!(made, Err(MakeError::Limit(OverLimit::Parents(PARENTS_LIMIT + 1))));
    assert_eq!(ana.history().version_vector().last(ANA), 0, "the step did not happen");
    assert_eq!(
        ana.store().missing_from(&VersionVector::default()).unwrap().len(),
        stored
    );
}

#[test]
fn a_step_of_as_many_sealed_bytes_as_the_limit_is_made() {
    let mut ana = document::replica(ANA);
    let typed = letters(SEALED_LIMIT - sealing_adds());
    let step = ana.make(AUTHOR, 0, typing(None, &typed), &AllowAll).unwrap();
    assert_eq!(SealedStep::seal(step).bytes.len(), SEALED_LIMIT);
}

#[test]
fn a_step_of_more_sealed_bytes_than_the_limit_is_never_made_and_the_next_takes_its_counter() {
    let mut ana = document::replica(ANA);
    let typed = letters(SEALED_LIMIT - sealing_adds() + 1);

    let made = ana.make(AUTHOR, 0, typing(None, &typed), &AllowAll).map(|_| ());

    assert_eq!(made, Err(MakeError::Limit(OverLimit::Bytes(SEALED_LIMIT + 1))));
    assert_eq!(words(&ana), "");
    assert_eq!(ana.store().step(dot(ANA, 1)), Ok(None), "nothing is stored");
    assert_eq!(ana.stacks(&Branch::Main, AUTHOR, ANA).undo, []);
    let next = ana.make(AUTHOR, 0, typing(None, "a"), &AllowAll).unwrap().id;
    assert_eq!(next, dot(ANA, 1));
}

#[test]
fn an_undo_after_more_heads_than_the_limit_is_never_made() {
    let mut ana = document::replica(ANA);
    ana.make(AUTHOR, 0, typing(None, "a"), &AllowAll).unwrap();
    receive_heads(&mut ana, PARENTS_LIMIT);

    let undone = ana.undo(AUTHOR, 0, &Branch::Main, &AllowAll).map(|_| ());

    assert_eq!(undone, Err(UndoError::Limit(OverLimit::Parents(PARENTS_LIMIT + 1))));
    assert_eq!(words(&ana), "a");
}

#[test]
fn a_claim_after_more_heads_than_the_limit_is_never_made() {
    let mut ana = document::replica(ANA);
    ana.make(AUTHOR, 0, typing(None, "a"), &AllowAll).unwrap();
    receive_heads(&mut ana, PARENTS_LIMIT);

    let claimed = ana
        .claim(AUTHOR, 0, &Branch::Main, vec![DotRange::of(dot(ANA, 1))])
        .map(|_| ());

    assert_eq!(claimed, Err(MakeError::Limit(OverLimit::Parents(PARENTS_LIMIT + 1))));
    assert_eq!(ana.lock_entries(), Vec::<&claudia_core::replication::LockEntry>::new());
}

#[test]
fn a_claim_of_more_sealed_bytes_than_the_limit_is_never_made_and_the_next_takes_its_counter() {
    let mut ana = document::replica(ANA);
    ana.make(AUTHOR, 0, typing(None, "a"), &AllowAll).unwrap();
    // Ranges of one character each, every other one, so that none joins the next: some 8 bytes each.
    let many = (0..SEALED_LIMIT / 4)
        .map(|number| DotRange::of(dot(ANA, 2 * u64::try_from(number).unwrap() + 1)))
        .collect();

    let claimed = ana.claim(AUTHOR, 0, &Branch::Main, many).map(|_| ());

    assert!(matches!(claimed, Err(MakeError::Limit(OverLimit::Bytes(bytes))) if bytes > SEALED_LIMIT));
    assert!(ana.store().locks().unwrap().is_empty(), "nothing is stored");
    let next = ana
        .claim(AUTHOR, 0, &Branch::Main, vec![DotRange::of(dot(ANA, 1))])
        .unwrap()
        .id;
    assert_eq!(next, dot(ANA, 1), "the lock stream's counter has no gap");
}

#[test]
fn a_session_whose_result_would_have_more_parents_than_the_limit_is_not_ended_and_stays_saved() {
    let mut ana = document::replica(ANA);
    ana.make(AUTHOR, 0, typing(None, "hello"), &AllowAll).unwrap();
    let mut session = ana.begin_session(AUTHOR, 0, &Branch::Main, text(), 0..5, 5).unwrap();
    session.type_text("!", 1);
    receive_heads(&mut ana, PARENTS_LIMIT);

    let ended = ana.end_session(&mut session, 2, &AllowAll).map(|_| ());

    assert_eq!(ended, Err(EndError::Limit(OverLimit::Parents(PARENTS_LIMIT + 1))));
    assert_eq!(words(&ana), "hello");
    assert!(ana.store().session().unwrap().is_some(), "the session stays saved");
    assert_eq!(ana.made_result(&session), None);
    assert_eq!(
        ana.recover(&[ANA], 3, &AllowAll).map(|_| ()),
        Err(RecoverError::Limit(OverLimit::Parents(PARENTS_LIMIT + 1))),
        "recovering meets the same limit"
    );
}

#[test]
fn a_refusal_over_a_limit_says_which_limit_and_by_how_much() {
    let bytes = OverLimit::Bytes(SEALED_LIMIT + 1);
    let parents = OverLimit::Parents(PARENTS_LIMIT + 1);
    assert_eq!(
        bytes.to_string(),
        "it would be 4194305 bytes sealed, more than the 4194304 other devices take"
    );
    assert_eq!(
        parents.to_string(),
        "it would have 1025 parents, more than the 1024 other devices take"
    );
    let made = MakeError::<std::convert::Infallible>::Limit(parents).to_string();
    assert_eq!(made, format!("the step is not made: {parents}"));
    let undone = UndoError::<std::convert::Infallible>::Limit(parents).to_string();
    assert_eq!(undone, format!("the undo is not made: {parents}"));
    let ended = EndError::<std::convert::Infallible>::Limit(bytes).to_string();
    assert_eq!(ended, format!("the session's result is not made: {bytes}"));
    let recovered = RecoverError::<std::convert::Infallible>::Limit(bytes).to_string();
    assert_eq!(recovered, format!("the saved session's result is not made: {bytes}"));
}
