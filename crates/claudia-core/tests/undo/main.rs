//! Undo per author and opening (D3031, D3074), case by case: core.md's behaviours of undo. Texts and stacks here;
//! registers, rows and branches in `work.rs`; three authors undoing and redoing everything in `property.rs`.

#[path = "../document/mod.rs"]
mod document;

mod property;
mod skipping;
mod work;

use claudia_core::replication::{
    AllowAll, AuthorId, Branch, Dot, DotRange, Key, OpeningId, Primitive, Primitives, Replica, Rights, Sequence,
    Stacks, Step, UndoError,
};

const ANA: OpeningId = OpeningId::from_random(0xa11a);
const BEN: OpeningId = OpeningId::from_random(0xbe11);
/// Ana, the author on her device.
const HER: AuthorId = AuthorId(1);
/// Ben, the author on his.
const HIM: AuthorId = AuthorId(2);

fn body() -> Key {
    Key::of_document("body")
}

fn text(replica: &Replica) -> String {
    replica.content().text(&body()).map_or_default(Sequence::text)
}

#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, where a held part is the failure wanted"
)]
fn make(replica: &mut Replica, author: AuthorId, primitives: Vec<Primitive>) -> Step<Primitives> {
    let step = replica
        .make(author, 0, Primitives(primitives), &AllowAll)
        .expect("nothing holds what it touches");
    step.clone()
}

/// The insert of `typed` after the visible character at `position`, or at the start.
fn typing(replica: &Replica, position: Option<usize>, typed: &str) -> Primitive {
    let after = position.and_then(|position| replica.content().text(&body())?.id_at(position));
    Primitive::Insert {
        sequence: body(),
        after,
        text: typed.to_owned(),
    }
}

/// Types `typed` at the end of the body.
fn type_at_end(replica: &mut Replica, author: AuthorId, typed: &str) -> Step<Primitives> {
    let end = text(replica).chars().count().checked_sub(1);
    let insert = typing(replica, end, typed);
    make(replica, author, vec![insert])
}

/// Deletes the visible characters from `first` to `last`, positions both included.
#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, where a missing text is the failure wanted"
)]
fn delete(replica: &mut Replica, author: AuthorId, first: usize, last: usize) -> Step<Primitives> {
    let text = replica
        .content()
        .text(&body())
        .expect("there is no text to delete from");
    let ranges = (first..=last)
        .filter_map(|position| text.id_at(position))
        .map(|dot| DotRange {
            opening: dot.opening,
            first: dot.counter,
            last: dot.counter,
        })
        .collect();
    make(
        replica,
        author,
        vec![Primitive::Delete {
            sequence: body(),
            ranges,
        }],
    )
}

fn undo(replica: &mut Replica, author: AuthorId) -> Result<Step<Primitives>, UndoError<std::convert::Infallible>> {
    replica
        .undo(author, 0, &Branch::Main, &AllowAll)
        .map(|undone| undone.step.clone())
}

fn redo(replica: &mut Replica, author: AuthorId) -> Result<Step<Primitives>, UndoError<std::convert::Infallible>> {
    replica
        .redo(author, 0, &Branch::Main, &AllowAll)
        .map(|undone| undone.step.clone())
}

fn stacks(replica: &mut Replica, author: AuthorId, opening: OpeningId) -> Stacks {
    replica.stacks(&Branch::Main, author, opening)
}

/// `to` receives every step `from` has.
fn pass_on(from: &Replica, to: &mut Replica) {
    for step in from.history().steps().to_vec() {
        let Ok(_) = to.receive(step, &AllowAll);
    }
}

#[test]
fn an_undo_is_a_new_step_naming_the_one_it_reverses() {
    let mut ana = document::replica(ANA);
    let typed = type_at_end(&mut ana, HER, "hello");
    let undone = undo(&mut ana, HER).expect("nothing undone");
    assert_eq!(undone.undoes, Some(typed.id));
    assert!(ana.history().is_undo(undone.id), "what reverses it is a redo");
    assert!(!ana.history().is_undo(typed.id));
    let nowhere = Dot {
        counter: 99,
        ..typed.id
    };
    assert!(!ana.history().is_undo(nowhere), "not delivered");
    assert_eq!(
        ana.history().steps().len(),
        3,
        "the creating step, the typing and its undo"
    );
    assert_eq!(text(&ana), "");
    assert!(ana.content().text(&body()).is_some_and(|text| text.contains(typed.id)));
    assert_eq!(undo(&mut ana, HER), Err(UndoError::Nothing));
    assert_eq!(
        UndoError::<std::convert::Infallible>::Nothing.to_string(),
        "there is nothing to undo or redo"
    );
}

#[test]
fn undoing_a_delete_brings_back_the_same_characters() {
    let mut ana = document::replica(ANA);
    let typed = type_at_end(&mut ana, HER, "hello");
    delete(&mut ana, HER, 1, 3);
    assert_eq!(text(&ana), "ho");
    undo(&mut ana, HER).expect("nothing undone");
    assert_eq!(text(&ana), "hello");
    let text = ana.content().text(&body());
    assert_eq!(text.and_then(|text| text.id_at(0)), Some(typed.id));
}

#[test]
fn my_undo_takes_only_my_steps() {
    let mut ana = document::replica(ANA);
    let mut ben = document::replica(BEN);
    type_at_end(&mut ana, HER, "ab");
    pass_on(&ana, &mut ben);
    type_at_end(&mut ben, HIM, "cd");
    pass_on(&ben, &mut ana);
    undo(&mut ana, HER).expect("nothing undone");
    assert_eq!(text(&ana), "cd");
    assert_eq!(
        undo(&mut ana, HIM),
        Err(UndoError::Nothing),
        "Ben's steps are on the stack of his opening"
    );
    pass_on(&ana, &mut ben);
    assert_eq!(text(&ben), "cd");
    undo(&mut ben, HIM).expect("nothing undone");
    assert_eq!(text(&ben), "");
}

#[test]
fn two_authors_in_one_opening_have_a_stack_each() {
    let mut ana = document::replica(ANA);
    let hers = type_at_end(&mut ana, HER, "ab");
    let his = type_at_end(&mut ana, HIM, "cd");
    assert_eq!(stacks(&mut ana, HER, ANA).undo, [hers.id]);
    assert_eq!(stacks(&mut ana, HIM, ANA).undo, [his.id]);
    undo(&mut ana, HER).expect("nothing undone");
    assert_eq!(text(&ana), "cd");
}

#[test]
fn a_character_deleted_by_two_comes_back_only_when_both_deletes_are_undone() {
    let mut ana = document::replica(ANA);
    let mut ben = document::replica(BEN);
    type_at_end(&mut ana, HER, "abc");
    pass_on(&ana, &mut ben);
    delete(&mut ana, HER, 1, 1);
    delete(&mut ben, HIM, 1, 2);
    pass_on(&ana, &mut ben);
    pass_on(&ben, &mut ana);
    undo(&mut ana, HER).expect("nothing undone");
    assert_eq!(text(&ana), "a");
    undo(&mut ben, HIM).expect("nothing undone");
    pass_on(&ana, &mut ben);
    pass_on(&ben, &mut ana);
    assert_eq!(text(&ana), "abc");
    assert_eq!(ana.content(), ben.content());
}

#[test]
fn a_colleagues_typing_inside_my_passage_stays_when_i_undo_it() {
    let mut ana = document::replica(ANA);
    let mut ben = document::replica(BEN);
    type_at_end(&mut ana, HER, "hello");
    pass_on(&ana, &mut ben);
    let inside = typing(&ben, Some(1), "XY");
    make(&mut ben, HIM, vec![inside]);
    pass_on(&ben, &mut ana);
    undo(&mut ana, HER).expect("text never meets");
    assert_eq!(text(&ana), "XY");
}

#[test]
fn redo_reverses_the_undo_and_a_new_edit_clears_redo() {
    let mut ana = document::replica(ANA);
    type_at_end(&mut ana, HER, "ab");
    type_at_end(&mut ana, HER, "cd");
    let undone = undo(&mut ana, HER).expect("nothing undone");
    assert_eq!(text(&ana), "ab");
    assert_eq!(stacks(&mut ana, HER, ANA).redo, [undone.id]);
    let redone = redo(&mut ana, HER).expect("nothing redone");
    assert_eq!(redone.undoes, Some(undone.id));
    assert_eq!(text(&ana), "abcd");
    undo(&mut ana, HER).expect("nothing undone");
    type_at_end(&mut ana, HER, "e");
    assert_eq!(stacks(&mut ana, HER, ANA).redo, []);
    assert_eq!(redo(&mut ana, HER), Err(UndoError::Nothing));
    assert_eq!(text(&ana), "abe");
}

#[test]
fn undo_and_redo_of_a_delete_go_back_and_forth() {
    let mut ana = document::replica(ANA);
    type_at_end(&mut ana, HER, "hello");
    delete(&mut ana, HER, 0, 1);
    for expected in ["hello", "llo", "hello", "llo"] {
        let done = if text(&ana) == "llo" {
            undo(&mut ana, HER)
        } else {
            redo(&mut ana, HER)
        };
        assert!(done.is_ok());
        assert_eq!(text(&ana), expected);
    }
}

#[test]
fn a_batch_is_one_unit() {
    let mut ana = document::replica(ANA);
    type_at_end(&mut ana, HER, "ab");
    let first = typing(&ana, None, "X");
    let last = typing(&ana, Some(1), "Y");
    make(&mut ana, HER, vec![first, last]);
    assert_eq!(text(&ana), "XabY");
    undo(&mut ana, HER).expect("nothing undone");
    assert_eq!(text(&ana), "ab");
}

#[test]
fn a_step_that_does_nothing_is_no_unit() {
    let mut ana = document::replica(ANA);
    let typed = type_at_end(&mut ana, HER, "ab");
    make(&mut ana, HER, vec![]);
    assert_eq!(stacks(&mut ana, HER, ANA).undo, [typed.id]);
}

/// Refuses every step of Ana's.
struct RefuseHer;

impl Rights<Primitives> for RefuseHer {
    fn allows(&self, step: &Step<Primitives>) -> bool {
        step.author != HER
    }

    fn allows_lock(&self, _entry: &claudia_core::replication::LockEntry) -> bool {
        true
    }
}

#[test]
fn a_refused_step_is_no_unit_and_a_refused_undo_undoes_nothing() {
    let mut ana = document::replica(ANA);
    let typed = type_at_end(&mut ana, HER, "ab");
    ana.make(HER, 0, Primitives(vec![typing(&ana, None, "x")]), &RefuseHer)
        .expect("nothing holds what it touches");
    assert_eq!(stacks(&mut ana, HER, ANA).undo, [typed.id]);
    assert!(
        ana.undo(HER, 0, &Branch::Main, &RefuseHer).is_ok(),
        "an undo is made, then refused"
    );
    assert_eq!(text(&ana), "ab");
    assert_eq!(stacks(&mut ana, HER, ANA).undo, [typed.id]);
}

#[test]
fn an_undo_that_names_a_step_on_no_stack_changes_no_stack() {
    let mut ben = document::replica(BEN);
    let mut ana = document::replica(ANA);
    let his = type_at_end(&mut ben, HIM, "ab");
    pass_on(&ben, &mut ana);
    let hers = type_at_end(&mut ana, HER, "c");
    let claim = ana
        .make(HER, 0, Primitives(vec![]), &AllowAll)
        .expect("nothing holds what it touches");
    let mut claim = claim.clone();
    claim.undoes = Some(his.id);
    let mut cem = document::replica(OpeningId::from_random(0xce11));
    pass_on(&ben, &mut cem);
    let Ok(_) = cem.receive(ana.history().steps()[2].clone(), &AllowAll);
    let Ok(_) = cem.receive(claim, &AllowAll);
    assert_eq!(stacks(&mut cem, HER, ANA).undo, [hers.id]);
    assert_eq!(stacks(&mut cem, HIM, BEN).undo, [his.id]);
}

#[test]
fn every_replica_and_a_replica_opened_again_derive_the_same_stacks() {
    let mut ana = document::replica(ANA);
    type_at_end(&mut ana, HER, "ab");
    type_at_end(&mut ana, HER, "cd");
    undo(&mut ana, HER).expect("nothing undone");
    let mut ben = document::replica(BEN);
    pass_on(&ana, &mut ben);
    let mut opened = Replica::open(ANA, ana.store().clone(), &AllowAll).expect("opened");
    let expected = stacks(&mut ana, HER, ANA);
    assert_eq!(expected.undo.len(), 1);
    assert_eq!(expected.redo.len(), 1);
    assert_eq!(stacks(&mut ben, HER, ANA), expected);
    assert_eq!(stacks(&mut opened, HER, ANA), expected);
    opened
        .redo(HER, 0, &Branch::Main, &AllowAll)
        .expect("the redo survives opening");
    assert_eq!(text(&opened), "abcd");
}

/// The dot of the visible character at `position` of the body.
fn id_at(replica: &Replica, position: usize) -> Option<Dot> {
    replica.content().text(&body())?.id_at(position)
}

#[test]
fn undoing_an_insert_another_device_deleted_and_undoing_that_delete_keeps_it_deleted() {
    let mut ana = document::replica(ANA);
    let mut ben = document::replica(BEN);
    type_at_end(&mut ana, HER, "ab");
    pass_on(&ana, &mut ben);
    let b = id_at(&ben, 1);
    delete(&mut ben, HIM, 1, 1);
    pass_on(&ben, &mut ana);
    undo(&mut ana, HER).expect("nothing undone");
    pass_on(&ana, &mut ben);
    undo(&mut ben, HIM).expect("nothing undone");
    assert_eq!(text(&ben), "");
    assert!(b.is_some_and(|b| ben.content().text(&body()).is_some_and(|text| text.contains(b))));
}

#[test]
fn undoing_an_insert_of_nothing_makes_an_undo_of_nothing() {
    let mut ana = document::replica(ANA);
    let nothing = typing(&ana, None, "");
    make(&mut ana, HER, vec![nothing]);
    let undone = undo(&mut ana, HER).expect("the unit is undone");
    assert_eq!(undone.payload, Primitives(vec![]));
}
