//! A refused unit is passed over, not blocking (D3059): Ctrl-Z undoes the topmost unit allowed now and says which
//! units above it it passed over; they stay on their stack. Redo alike. A unit held by someone else's claim still
//! waits (`tests/locks/refusal.rs`).

use claudia_core::replication::{
    AllowAll, AuthorId, Branch, DotRange, Key, PassedOver, Primitive, Primitives, Replica, Step, UndoError, Value,
};

use super::{ANA, BEN, HER, HIM, make, pass_on, stacks, text, type_at_end};

/// What an undo or a redo made, and what it passed over.
type Reversed = Result<(Step<Primitives>, Vec<PassedOver>), UndoError<std::convert::Infallible>>;

fn undo(replica: &mut Replica, author: AuthorId) -> Reversed {
    replica
        .undo(author, 0, &Branch::Main, &AllowAll)
        .map(|undone| (undone.step.clone(), undone.passed_over))
}

fn redo(replica: &mut Replica, author: AuthorId) -> Reversed {
    replica
        .redo(author, 0, &Branch::Main, &AllowAll)
        .map(|undone| (undone.step.clone(), undone.passed_over))
}

fn name() -> Key {
    Key::of_document("name")
}

fn colour() -> Key {
    Key::of_document("colour")
}

fn setting(replica: &Replica, key: Key, value: i64) -> Primitive {
    replica.content().registers().setting(key, Some(Value::Integer(value)))
}

fn value<'a>(replica: &'a Replica, key: &Key) -> Option<&'a Value> {
    replica.content().registers().value(key)
}

/// Ben sets `key` to `value` on his replica after all Ana did, and Ana receives it.
fn ben_sets(ana: &mut Replica, key: Key, value: i64) -> Step<Primitives> {
    let mut ben = crate::document::replica(BEN);
    pass_on(ana, &mut ben);
    let set = setting(&ben, key, value);
    let his = make(&mut ben, HIM, vec![set]);
    pass_on(&ben, ana);
    his
}

#[test]
fn a_refused_unit_is_passed_over_and_the_one_beneath_it_undone() {
    let mut ana = crate::document::replica(ANA);
    let typed = type_at_end(&mut ana, HER, "hello");
    let set = setting(&ana, colour(), 5);
    let coloured = make(&mut ana, HER, vec![set]);
    let his = ben_sets(&mut ana, colour(), 6);

    let (undone, passed_over) = undo(&mut ana, HER).expect("the typing is not refused");
    assert_eq!(undone.undoes, Some(typed.id));
    assert_eq!(
        passed_over,
        [PassedOver {
            unit: coloured.id,
            by: [his.id].into()
        }]
    );
    assert_eq!(text(&ana), "");
    assert_eq!(value(&ana, &colour()), Some(&Value::Integer(6)));
    let stacks = stacks(&mut ana, HER, ANA);
    assert_eq!(stacks.undo, [coloured.id], "the unit passed over stays");
    assert_eq!(stacks.redo, [undone.id]);
}

#[test]
fn an_undo_that_passes_over_nothing_says_so() {
    let mut ana = crate::document::replica(ANA);
    type_at_end(&mut ana, HER, "hello");
    let (_, passed_over) = undo(&mut ana, HER).expect("nothing undone");
    assert_eq!(passed_over, Vec::new());
}

#[test]
fn when_every_unit_is_refused_nothing_is_undone_and_each_is_named_from_the_top() {
    let mut ana = crate::document::replica(ANA);
    let set = setting(&ana, name(), 1);
    let named = make(&mut ana, HER, vec![set]);
    let set = setting(&ana, colour(), 5);
    let coloured = make(&mut ana, HER, vec![set]);
    let mut ben = crate::document::replica(BEN);
    pass_on(&ana, &mut ben);
    let both = vec![setting(&ben, name(), 2), setting(&ben, colour(), 6)];
    let his = make(&mut ben, HIM, both);
    pass_on(&ben, &mut ana);
    let before = ana.history().steps().len();

    let refused = undo(&mut ana, HER).unwrap_err();
    assert_eq!(
        refused,
        UndoError::Refused {
            passed_over: vec![
                PassedOver {
                    unit: coloured.id,
                    by: [his.id].into()
                },
                PassedOver {
                    unit: named.id,
                    by: [his.id].into()
                },
            ]
        }
    );
    assert!(refused.to_string().contains("overwrite"));
    assert_eq!(ana.history().steps().len(), before);
    assert_eq!(stacks(&mut ana, HER, ANA).undo, [named.id, coloured.id]);
}

/// Must not break: E18.1. The key risk of passing over a refused unit: undoing a unit beneath it as if the one passed
/// over were undone, overwriting what it set while it stays done.
#[test]
fn must_not_break_a_unit_beneath_one_passed_over_is_not_undone_through_it() {
    let mut ana = crate::document::replica(ANA);
    let set = setting(&ana, name(), 1);
    let named = make(&mut ana, HER, vec![set]);
    let both = vec![setting(&ana, name(), 2), setting(&ana, colour(), 5)];
    let renamed = make(&mut ana, HER, both);
    let his = ben_sets(&mut ana, colour(), 6);

    assert_eq!(
        undo(&mut ana, HER).unwrap_err(),
        UndoError::Refused {
            passed_over: vec![
                PassedOver {
                    unit: renamed.id,
                    by: [his.id].into()
                },
                PassedOver {
                    unit: named.id,
                    by: [renamed.id].into()
                },
            ]
        },
        "the first name is set back only after the second, which Ben's colour refuses"
    );
    assert_eq!(value(&ana, &name()), Some(&Value::Integer(2)));
}

#[test]
fn a_refused_redo_is_passed_over_too() {
    let mut ana = crate::document::replica(ANA);
    let set = setting(&ana, colour(), 5);
    make(&mut ana, HER, vec![set]);
    let set = setting(&ana, name(), 1);
    make(&mut ana, HER, vec![set]);
    let (unnamed, _) = undo(&mut ana, HER).expect("nothing undone");
    let (uncoloured, _) = undo(&mut ana, HER).expect("nothing undone");
    let his = ben_sets(&mut ana, colour(), 6);

    let (redone, passed_over) = redo(&mut ana, HER).expect("the name is not refused");
    assert_eq!(redone.undoes, Some(unnamed.id));
    assert_eq!(
        passed_over,
        [PassedOver {
            unit: uncoloured.id,
            by: [his.id].into()
        }]
    );
    assert_eq!(value(&ana, &name()), Some(&Value::Integer(1)));
    assert_eq!(value(&ana, &colour()), Some(&Value::Integer(6)));
}

#[test]
fn a_held_unit_beneath_one_passed_over_waits_and_nothing_beneath_it_is_undone() {
    let mut ana = crate::document::replica(ANA);
    let typed = type_at_end(&mut ana, HER, "hello");
    let set = setting(&ana, colour(), 5);
    make(&mut ana, HER, vec![set]);
    let mut ben = crate::document::replica(BEN);
    pass_on(&ana, &mut ben);
    let set = setting(&ben, colour(), 6);
    make(&mut ben, HIM, vec![set]);
    let his = ben
        .claim(HIM, 0, &Branch::Main, vec![DotRange::of(typed.id)])
        .expect("nothing else holds it")
        .clone();
    pass_on(&ben, &mut ana);
    let Ok(_) = ana.receive_lock(his.clone(), &AllowAll);
    let before = ana.history().steps().len();

    assert_eq!(undo(&mut ana, HER), Err(UndoError::Held { claim: his.id }));
    assert_eq!(ana.history().steps().len(), before);
    assert_eq!(text(&ana), "hello");
}
