//! Two devices typing at once next to a paragraph break (D3121's why): the lock never reaches beyond the caret's
//! paragraph, so the end of one paragraph and the start of the next can be typed in at once, and Backspace at a
//! paragraph's start may join it to a paragraph whose end someone else holds.

use claudia_composes::{TypingError, TypingFailure};
use claudia_core::replication::{
    AllowAll, AuthorId, Branch, Dot, LockEntry, LockKind, MakeError, OpeningId, Pending, Replica, SessionChar,
};

use super::{SECOND, command, kept, replace, shown, two_paragraphs, typing};
use crate::common::{ANA, HER, HIM, body, dot, exchange, insert, make};

/// Each replica receives every claim and release of the other.
fn exchange_locks(ana: &mut Replica, ben: &mut Replica) {
    for entry in ben.lock_entries().into_iter().cloned().collect::<Vec<_>>() {
        let Ok(_) = ana.receive_lock(entry, &AllowAll);
    }
    for entry in ana.lock_entries().into_iter().cloned().collect::<Vec<_>>() {
        let Ok(_) = ben.receive_lock(entry, &AllowAll);
    }
}

/// The claim of `author` that `replica` holds on main.
#[expect(clippy::expect_used, reason = "a helper of the tests")]
fn claim_of(replica: &Replica, author: AuthorId) -> Dot {
    replica
        .claims(&Branch::Main)
        .iter()
        .find(|claim| claim.author == author)
        .expect("a claim of theirs")
        .id
}

/// `replica` receives the lock entries a typing command or an ending handed out.
fn hand_over(replica: &mut Replica, entries: Vec<LockEntry>) {
    for entry in entries {
        let Ok(_) = replica.receive_lock(entry, &AllowAll);
    }
}

/// Every step and every lock entry, both ways.
fn meet(ana: &mut Replica, ben: &mut Replica) {
    exchange(ana, ben);
    exchange_locks(ana, ben);
}

#[test]
fn the_end_of_one_paragraph_and_the_start_of_the_next_are_typed_in_at_once() {
    let (mut ana, mut ben) = two_paragraphs();
    let (mut hers, mut his) = (typing(), typing());
    replace(&mut hers, &mut ana, &command(HER, Some(kept(12)), None, "!"), 1).expect("nothing holds it");
    replace(&mut his, &mut ben, &command(HIM, Some(kept(13)), None, "S"), 1).expect("nothing holds it");
    exchange_locks(&mut ana, &mut ben);
    assert_eq!(
        ana.claims(&Branch::Main).len(),
        2,
        "neither claim holds what the other does"
    );
    assert_eq!(ben.claims(&Branch::Main).len(), 2);
    hers.end_session(&mut ana, 2, &AllowAll).expect("the store keeps it");
    his.end_session(&mut ben, 2, &AllowAll).expect("the store keeps it");
    meet(&mut ana, &mut ben);
    assert_eq!(shown(&ana), "¶hello world!¶Ssecond line");
    assert_eq!(shown(&ben), shown(&ana));
    assert!(ana.main().pending().is_empty(), "nothing waited for a lock");
}

#[test]
fn backspace_joins_a_paragraph_to_one_whose_end_someone_else_holds() {
    let (mut ana, mut ben) = two_paragraphs();
    let mut his = typing();
    replace(&mut his, &mut ben, &command(HIM, Some(kept(12)), None, "?"), 1).expect("nothing holds it");
    exchange_locks(&mut ana, &mut ben);
    let mut hers = typing();
    let second = SessionChar::Dot(SECOND);
    let joined = replace(
        &mut hers,
        &mut ana,
        &command(HER, Some(kept(12)), Some((second, second)), ""),
        2,
    )
    .expect("the break is not held");
    assert!(joined.step.is_some());
    meet(&mut ana, &mut ben);
    replace(
        &mut his,
        &mut ben,
        &command(HIM, Some(SessionChar::Local(1)), None, "!"),
        3,
    )
    .expect("his session goes on");
    his.end_session(&mut ben, 4, &AllowAll).expect("the store keeps it");
    meet(&mut ana, &mut ben);
    assert_eq!(shown(&ana), "¶hello world?!second line");
    assert_eq!(shown(&ben), shown(&ana));
    assert!(ben.main().pending().is_empty(), "her step touched nothing he held");
}

/// A step turned pending behind someone else's claim is hidden on its author's replica too: the live session that
/// holds its characters still takes what is typed after them, and nothing is lost once the claim is released. Its
/// result names none of them (Taiga #1115): typed after her own hidden Enter, "yx" goes after the "d" before it, so it
/// ends before the break, not after it.
#[test]
fn a_session_types_on_after_characters_a_claim_hid() {
    let (mut ana, mut ben) = two_paragraphs();
    let mut his = typing();
    replace(&mut his, &mut ben, &command(HIM, Some(kept(12)), None, "?"), 1).expect("nothing holds it");
    let mut hers = typing();
    let enter = replace(&mut hers, &mut ana, &command(HER, Some(kept(12)), None, "¶"), 1).expect("she knows no claim");
    let new = enter.step.expect("a step of its own").id;
    let break_of_hers = SessionChar::Dot(new);
    replace(&mut hers, &mut ana, &command(HER, Some(break_of_hers), None, "x"), 2).expect("nothing holds it");
    exchange_locks(&mut ana, &mut ben);
    assert!(!body(&ana).contains(new), "her Enter is pending behind his claim");
    let typed = replace(&mut hers, &mut ana, &command(HER, Some(break_of_hers), None, "y"), 3)
        .expect("the session holds the character before its stretch");
    assert_eq!(typed.ended, None);
    hers.end_session(&mut ana, 4, &AllowAll).expect("the store keeps it");
    his.end_session(&mut ben, 4, &AllowAll).expect("the store keeps it");
    meet(&mut ana, &mut ben);
    meet(&mut ana, &mut ben);
    assert_eq!(shown(&ana), "¶hello worldyx?¶¶second line");
    assert_eq!(shown(&ben), shown(&ana));
}

/// Beyond the live session only the text counts: a command that names her own character a claim hid, and reaches
/// outside the session, is held by that claim, and the session lives on (Taiga #1200).
#[test]
fn a_command_beyond_the_session_naming_her_character_a_claim_hid_is_held_by_it() {
    let (mut ana, mut ben) = two_paragraphs();
    let mut his = typing();
    replace(&mut his, &mut ben, &command(HIM, Some(kept(12)), None, "?"), 1).expect("nothing holds it");
    let mut hers = typing();
    let enter = replace(&mut hers, &mut ana, &command(HER, Some(kept(12)), None, "¶"), 1).expect("she knows no claim");
    let break_of_hers = SessionChar::Dot(enter.step.expect("a step of its own").id);
    replace(&mut hers, &mut ana, &command(HER, Some(break_of_hers), None, "x"), 2).expect("nothing holds it");
    exchange_locks(&mut ana, &mut ben);
    let his_claim = claim_of(&ana, HIM);
    let far = Some((kept(20), kept(20)));
    let refused = replace(&mut hers, &mut ana, &command(HER, Some(break_of_hers), far, ""), 3).map_err(|error| *error);
    assert!(
        matches!(
            refused,
            Err(TypingError {
                made: None,
                locks: _,
                ended: None,
                why: TypingFailure::Make(MakeError::Held { claim })
            }) if claim == his_claim
        ),
        "{refused:?}"
    );
    assert_eq!(
        hers.live().map(claudia_core::replication::Session::preview).as_deref(),
        Some("x")
    );
}

/// The result of a session whose claim lost is pending behind the winner and hidden on its own replica: a command
/// that ends the session and names one of its characters is held by the winner's claim, with the session ended (D3120,
/// "A lost lock"; Taiga #1200).
#[test]
fn a_command_naming_a_character_of_a_session_whose_claim_lost_is_held_by_the_winner_once_it_ended() {
    let (mut ana, mut ben) = two_paragraphs();
    let (mut hers, mut his) = (typing(), typing());
    replace(&mut hers, &mut ana, &command(HER, Some(kept(12)), None, "!"), 1).expect("nothing holds it");
    replace(&mut his, &mut ben, &command(HIM, Some(kept(12)), None, "?"), 1).expect("nothing holds it");
    exchange_locks(&mut ana, &mut ben);
    assert_eq!(ben.claims(&Branch::Main).len(), 1, "one claim won");
    let winner = ben.claims(&Branch::Main)[0].id;
    let (loser, typing, author) = if ben.claims(&Branch::Main)[0].author == HER {
        (&mut ben, &mut his, HIM)
    } else {
        (&mut ana, &mut hers, HER)
    };
    let refused = replace(
        typing,
        loser,
        &command(author, Some(SessionChar::Local(1)), None, "¶"),
        2,
    )
    .map_err(|error| *error);
    let Err(TypingError {
        made: None,
        locks: _,
        ended: Some(ended),
        why: TypingFailure::Make(MakeError::Held { claim }),
    }) = refused
    else {
        panic!("held once the session ended: {refused:?}");
    };
    assert_eq!(claim, winner, "held by the claim that won");
    let pending = ended.names.first().map(|&(_, dot)| SessionChar::Dot(dot));
    assert!(
        matches!(
            typing.refusal_beyond_session(loser, &command(author, pending, None, "x")),
            Some(TypingFailure::Make(MakeError::Held { claim })) if claim == winner
        ),
        "the document host is given the same answer for another window"
    );
    assert!(
        typing
            .refusal_beyond_session(loser, &command(author, Some(kept(12)), None, "x"))
            .is_none(),
        "the text holds the character the result went after"
    );
    assert!(
        ended.step.is_some(),
        "the result is made all the same, pending behind the winner"
    );
}

/// A session's result never names a character a third device's claim hid (Taiga #1115): Carl's "x" turns pending
/// behind Ben's claim while Ana's session holds it, so her "y" typed after it goes after the "d" before it instead, and
/// waits for Ben's release. Ben, who receives her result before Carl's step, ends with the same text as she does.
#[test]
fn a_result_typed_after_a_character_a_claim_hid_ends_the_same_everywhere() {
    let (mut ana, mut ben) = two_paragraphs();
    let mut carl = Replica::new(OpeningId::from_random(0xca11));
    for step in ana.history().steps().to_vec() {
        let Ok(_) = carl.receive(step, &AllowAll);
    }
    let x = make(&mut carl, HIM, vec![insert(Some(dot(ANA, 12)), "x")]);
    for step in carl.history().steps().to_vec() {
        let Ok(_) = ana.receive(step, &AllowAll);
    }
    let mut hers = typing();
    let her_claim = replace(
        &mut hers,
        &mut ana,
        &command(HER, Some(SessionChar::Dot(x)), None, "y"),
        1,
    )
    .expect("nothing holds it")
    .locks;
    let mut his = typing();
    let his_claim = replace(&mut his, &mut ben, &command(HIM, Some(kept(11)), None, ""), 1)
        .expect("nothing holds it")
        .locks;
    hand_over(&mut ana, his_claim);
    hand_over(&mut ben, her_claim);
    assert!(!body(&ana).contains(x), "Carl's step is pending behind Ben's claim");
    let her_ending = hers.end_session(&mut ana, 2, &AllowAll).expect("the store keeps it");
    let result = her_ending.ended.and_then(|ended| ended.step).expect("a result");
    assert!(
        matches!(ana.main().pending().get(&result.id), Some(Pending::Hidden { .. })),
        "her result goes after the \"d\" Ben holds, so it waits for his release"
    );
    assert!(
        matches!(
            her_ending.locks[..],
            [LockEntry {
                kind: LockKind::Release { .. },
                ..
            }]
        ),
        "her ending hands out her release"
    );
    let Ok(_) = ben.receive(result, &AllowAll);
    for step in carl.history().steps().to_vec() {
        let Ok(_) = ben.receive(step, &AllowAll);
    }
    hand_over(&mut ben, her_ending.locks);
    let his_ending = his.end_session(&mut ben, 3, &AllowAll).expect("the store keeps it");
    hand_over(&mut ana, his_ending.locks);
    exchange(&mut ana, &mut ben);
    assert_eq!(
        shown(&ana),
        "¶hello worldyx¶second line",
        "Taiga #1115's cost: \"y\" stands before \"x\""
    );
    assert_eq!(shown(&ben), shown(&ana));
}
