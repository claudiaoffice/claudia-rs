//! Undo that would overwrite a colleague's work is refused, consuming nothing (D3031): registers and rows by their
//! footprints (D3030). And undo on branches: stacks follow the branch (D3036), and an undo is checked against its own
//! branch only (D3059).

use claudia_core::replication::{
    AllowAll, Branch, Dot, DotRange, Key, OpeningId, PassedOver, Primitive, Primitives, Replica, Sequence, Step,
    UndoError, Value,
};

use super::{ANA, BEN, HER, HIM, body, make, pass_on, redo, stacks, text, type_at_end, undo};

#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, where a missing row is the failure wanted"
)]
fn cell(replica: &Replica, row: usize) -> Key {
    let id = rows(replica)
        .and_then(|rows| rows.id_at(row))
        .expect("there is such a row");
    Key::of(id, "cell")
}

/// The error of an undo that passed over every unit of `passed_over`, each with the steps its undo would meet.
fn refused_by<const N: usize>(passed_over: [(Dot, &[Dot]); N]) -> UndoError<std::convert::Infallible> {
    UndoError::Refused {
        passed_over: passed_over
            .into_iter()
            .map(|(unit, by)| PassedOver {
                unit,
                by: by.iter().copied().collect(),
            })
            .collect(),
    }
}

fn rows_key() -> Key {
    Key::of_document("rows")
}

fn rows(replica: &Replica) -> Option<&Sequence<()>> {
    replica.content().id_list(&rows_key())
}

fn row_count(replica: &Replica) -> usize {
    rows(replica).map_or_default(Sequence::len)
}

fn name() -> Key {
    Key::of_document("name")
}

fn setting(replica: &Replica, key: Key, value: i64) -> Primitive {
    replica.content().registers().setting(key, Some(Value::Integer(value)))
}

fn value<'a>(replica: &'a Replica, key: &Key) -> Option<&'a Value> {
    replica.content().registers().value(key)
}

#[test]
fn undoing_a_set_sets_back_the_value_seen_before() {
    let mut ana = crate::document::replica(ANA);
    for number in [1, 2] {
        let set = setting(&ana, name(), number);
        make(&mut ana, HER, vec![set]);
    }
    undo(&mut ana, HER).expect("nothing undone");
    assert_eq!(value(&ana, &name()), Some(&Value::Integer(1)));
    undo(&mut ana, HER).expect("my own undo is no colleague's work");
    assert_eq!(value(&ana, &name()), None);
    redo(&mut ana, HER).expect("nothing redone");
    assert_eq!(value(&ana, &name()), Some(&Value::Integer(1)));
}

#[test]
fn an_undo_that_would_overwrite_a_colleagues_set_is_refused_and_consumes_nothing() {
    let mut ana = crate::document::replica(ANA);
    let mut ben = crate::document::replica(BEN);
    let set = setting(&ana, name(), 1);
    let mine = make(&mut ana, HER, vec![set]);
    pass_on(&ana, &mut ben);
    let set = setting(&ben, name(), 2);
    let his = make(&mut ben, HIM, vec![set]);
    pass_on(&ben, &mut ana);
    let before = ana.history().steps().len();
    let refused = undo(&mut ana, HER).unwrap_err();
    assert_eq!(refused, refused_by([(mine.id, &[his.id])]));
    assert!(refused.to_string().contains("overwrite"));
    assert_eq!(ana.history().steps().len(), before);
    assert_eq!(stacks(&mut ana, HER, ANA).undo, [mine.id]);
    assert_eq!(value(&ana, &name()), Some(&Value::Integer(2)));
}

#[test]
fn an_undo_meets_a_set_made_at_once_that_lost() {
    let mut ana = crate::document::replica(ANA);
    let mut ben = crate::document::replica(BEN);
    let set = setting(&ben, name(), 2);
    let his = make(&mut ben, HIM, vec![set]);
    // Ana's set comes later by timestamp and wins; Ben's stands as the loser.
    let typed = type_at_end(&mut ana, HER, "x");
    let set = setting(&ana, name(), 1);
    let mine = make(&mut ana, HER, vec![set]);
    pass_on(&ben, &mut ana);
    assert_eq!(value(&ana, &name()), Some(&Value::Integer(1)));
    let undone = ana
        .undo(HER, 0, &Branch::Main, &AllowAll)
        .expect("the typing is not refused");
    assert_eq!(undone.step.undoes, Some(typed.id), "the set is passed over");
    assert_eq!(
        undone.passed_over,
        [PassedOver {
            unit: mine.id,
            by: [his.id].into()
        }]
    );
}

#[test]
fn another_property_of_the_same_thing_does_not_meet() {
    let mut ana = crate::document::replica(ANA);
    let mut ben = crate::document::replica(BEN);
    let set = setting(&ana, name(), 1);
    make(&mut ana, HER, vec![set]);
    pass_on(&ana, &mut ben);
    let set = setting(&ben, Key::of_document("colour"), 2);
    make(&mut ben, HIM, vec![set]);
    pass_on(&ben, &mut ana);
    undo(&mut ana, HER).expect("another property is not overwritten");
    assert_eq!(value(&ana, &name()), None);
}

fn insert_rows(replica: &mut Replica, author: claudia_core::replication::AuthorId, count: u32) -> Step<Primitives> {
    let insert = Primitive::InsertIds {
        sequence: rows_key(),
        after: None,
        count,
    };
    make(replica, author, vec![insert])
}

#[test]
fn undoing_rows_a_colleague_wrote_in_is_refused_and_another_row_is_not() {
    let mut ana = crate::document::replica(ANA);
    let mut ben = crate::document::replica(BEN);
    let first = insert_rows(&mut ana, HER, 2);
    insert_rows(&mut ana, HER, 1);
    pass_on(&ana, &mut ben);
    // Row 1 and 2 are the first step's; row 0 the second's.
    let set = setting(&ben, cell(&ben, 2), 5);
    let his = make(&mut ben, HIM, vec![set]);
    pass_on(&ben, &mut ana);
    undo(&mut ana, HER).expect("another row is not overwritten");
    assert_eq!(row_count(&ana), 2);
    assert_eq!(undo(&mut ana, HER), Err(refused_by([(first.id, &[his.id])])));
    assert_eq!(row_count(&ana), 2);
}

#[test]
fn undoing_a_row_removal_brings_the_rows_back_with_their_ids() {
    let mut ana = crate::document::replica(ANA);
    insert_rows(&mut ana, HER, 3);
    let ids: Vec<_> = (0..3).filter_map(|row| rows(&ana)?.id_at(row)).collect();
    let remove = Primitive::DeleteIds {
        sequence: rows_key(),
        ranges: vec![DotRange {
            opening: ANA,
            first: ids[0].counter,
            last: ids[1].counter,
        }],
    };
    make(&mut ana, HER, vec![remove]);
    assert_eq!(row_count(&ana), 1);
    undo(&mut ana, HER).expect("nothing undone");
    let back: Vec<_> = (0..3).filter_map(|row| rows(&ana)?.id_at(row)).collect();
    assert_eq!(back, ids);
    redo(&mut ana, HER).expect("nothing redone");
    assert_eq!(row_count(&ana), 1);
}

#[test]
fn an_undo_that_names_a_row_a_colleague_removed_is_refused() {
    let mut ana = crate::document::replica(ANA);
    let mut ben = crate::document::replica(BEN);
    let inserted = insert_rows(&mut ana, HER, 1);
    let set = setting(&ana, cell(&ana, 0), 1);
    let mine = make(&mut ana, HER, vec![set]);
    pass_on(&ana, &mut ben);
    let row = rows(&ben).and_then(|rows| rows.id_at(0)).expect("a row");
    let remove = Primitive::DeleteIds {
        sequence: rows_key(),
        ranges: vec![DotRange {
            opening: row.opening,
            first: row.counter,
            last: row.counter,
        }],
    };
    let his = make(&mut ben, HIM, vec![remove]);
    pass_on(&ben, &mut ana);
    assert_eq!(
        undo(&mut ana, HER),
        Err(refused_by([(mine.id, &[his.id]), (inserted.id, &[mine.id])])),
        "the row is not removed beneath the cell Ana set, which stays done"
    );
}

#[test]
fn stacks_follow_the_branch() {
    let mut ana = crate::document::replica(ANA);
    type_at_end(&mut ana, HER, "ab");
    let checkpoint = Branch::From(ana.main().heads().clone());
    type_at_end(&mut ana, HER, "cd");
    let insert = Primitive::Insert {
        sequence: body(),
        after: None,
        text: "X".to_owned(),
    };
    let started = ana
        .make_on(HER, 0, &checkpoint, Primitives(vec![insert]), &AllowAll)
        .expect("nothing holds what it touches");
    let branch = Branch::Id(started.id);
    // On the branch: "X" then, before the checkpoint, "ab"; main keeps "abcd" and its own stack.
    for expected in ["ab", ""] {
        ana.undo(HER, 0, &branch, &AllowAll).expect("nothing undone");
        let content = ana.branch(&branch).content();
        assert_eq!(content.text(&body()).map_or_default(Sequence::text), expected);
    }
    assert_eq!(text(&ana), "abcd");
    assert_eq!(stacks(&mut ana, HER, ANA).undo.len(), 2);
    undo(&mut ana, HER).expect("nothing undone");
    assert_eq!(text(&ana), "ab");
}

#[test]
fn my_own_step_made_at_once_on_another_branch_counts_as_someone_elses() {
    let mut ana = crate::document::replica(ANA);
    let checkpoint = Branch::From(ana.main().heads().clone());
    let set = setting(&ana, name(), 1);
    let started = ana
        .make_on(HER, 0, &checkpoint, Primitives(vec![set]), &AllowAll)
        .expect("nothing holds what it touches");
    let started = started.clone();
    let branch = Branch::Id(started.id);
    let set = setting(&ana, name(), 2);
    let on_main = make(&mut ana, HER, vec![set]);
    ana.merge(HER, 0, &Branch::Main, &[branch], Primitives(vec![]), &AllowAll)
        .expect("nothing holds what it touches");
    // On main: Ana's set from the branch is not on top; the one made on main is, and stands with it.
    assert_eq!(
        stacks(&mut ana, HER, ANA).undo,
        [started.id, on_main.id],
        "the steps of the branch merged come in the order made"
    );
    assert_eq!(
        undo(&mut ana, HER),
        Err(refused_by([(on_main.id, &[started.id]), (started.id, &[on_main.id])]))
    );
}

#[test]
fn an_opening_undoes_what_it_did_not_what_its_author_did_elsewhere() {
    let mut laptop = crate::document::replica(ANA);
    let mut phone = crate::document::replica(OpeningId::from_random(0xf0e));
    type_at_end(&mut laptop, HER, "ab");
    pass_on(&laptop, &mut phone);
    assert_eq!(undo(&mut phone, HER), Err(UndoError::Nothing));
    undo(&mut laptop, HER).expect("nothing undone");
    assert_eq!(text(&laptop), "");
    assert_eq!(text(&phone), "ab");
}

#[test]
fn work_on_another_branch_does_not_refuse_an_undo() {
    let mut ana = crate::document::replica(ANA);
    let mut ben = crate::document::replica(BEN);
    let set = setting(&ana, name(), 1);
    make(&mut ana, HER, vec![set]);
    pass_on(&ana, &mut ben);
    let restored = Branch::From(ben.main().heads().clone());
    let set = setting(&ben, name(), 2);
    ben.make_on(HIM, 0, &restored, Primitives(vec![set]), &AllowAll)
        .expect("nothing holds what it touches");
    pass_on(&ben, &mut ana);
    undo(&mut ana, HER).expect("Ben's set is on his branch, not on main");
    assert_eq!(value(&ana, &name()), None);
}

#[test]
fn a_removal_held_out_of_the_branch_does_not_refuse_an_undo() {
    let mut ana = crate::document::replica(ANA);
    let mut ben = crate::document::replica(BEN);
    insert_rows(&mut ana, HER, 1);
    pass_on(&ana, &mut ben);
    let set = setting(&ana, cell(&ana, 0), 1);
    make(&mut ana, HER, vec![set]);
    let row = rows(&ben).and_then(|rows| rows.id_at(0)).expect("a row");
    let remove = Primitive::DeleteIds {
        sequence: rows_key(),
        ranges: vec![DotRange {
            opening: row.opening,
            first: row.counter,
            last: row.counter,
        }],
    };
    let his = make(&mut ben, HIM, vec![remove]);
    pass_on(&ben, &mut ana);
    assert!(
        ana.main().crossings().contains_key(&his.id),
        "the removal crossed Ana's writing"
    );
    undo(&mut ana, HER).expect("the row is still there on main");
    assert_eq!(value(&ana, &Key::of(row, "cell")), None);
}

#[test]
fn another_authors_later_set_in_my_opening_refuses_my_undo() {
    let mut ana = crate::document::replica(ANA);
    let set = setting(&ana, name(), 1);
    let mine = make(&mut ana, HER, vec![set]);
    let set = setting(&ana, name(), 2);
    let his = make(&mut ana, HIM, vec![set]);
    assert_eq!(undo(&mut ana, HER), Err(refused_by([(mine.id, &[his.id])])));
}

#[test]
fn a_set_is_set_back_to_the_value_of_its_own_register_when_the_step_before_set_several() {
    let mut ana = crate::document::replica(ANA);
    let colour = Key::of_document("colour");
    let both = vec![setting(&ana, name(), 1), setting(&ana, colour.clone(), 5)];
    make(&mut ana, HER, both);
    let set = setting(&ana, name(), 2);
    make(&mut ana, HER, vec![set]);
    undo(&mut ana, HER).expect("nothing undone");
    assert_eq!(value(&ana, &name()), Some(&Value::Integer(1)));
    assert_eq!(value(&ana, &colour), Some(&Value::Integer(5)));
}

#[test]
fn redoing_a_removal_held_out_of_the_branch_does_not_remove_what_it_crossed() {
    let mut ana = crate::document::replica(ANA);
    let mut ben = crate::document::replica(BEN);
    insert_rows(&mut ana, HER, 1);
    pass_on(&ana, &mut ben);
    let set = setting(&ana, cell(&ana, 0), 1);
    make(&mut ana, HER, vec![set]);
    let row = rows(&ben).and_then(|rows| rows.id_at(0)).expect("a row");
    let remove = Primitive::DeleteIds {
        sequence: rows_key(),
        ranges: vec![DotRange {
            opening: row.opening,
            first: row.counter,
            last: row.counter,
        }],
    };
    make(&mut ben, HIM, vec![remove]);
    pass_on(&ana, &mut ben);
    assert_eq!(row_count(&ben), 1, "the removal crossed Ana's writing and is held out");
    undo(&mut ben, HIM).expect("nothing undone");
    redo(&mut ben, HIM).expect("nothing redone");
    assert_eq!(row_count(&ben), 1, "the redo removed the row Ana wrote in");
    assert_eq!(value(&ben, &Key::of(row, "cell")), Some(&Value::Integer(1)));
}

/// The value of the name on `branch` of `replica`.
fn name_on(replica: &mut Replica, branch: &Branch) -> Option<Value> {
    replica.branch(branch).content().registers().value(&name()).cloned()
}

#[test]
fn an_undo_on_main_and_an_undo_on_an_offline_branch_never_touch_each_other() {
    let mut ana = crate::document::replica(ANA);
    let mut ben = crate::document::replica(BEN);
    let set = setting(&ana, name(), 1);
    make(&mut ana, HER, vec![set]);
    pass_on(&ana, &mut ben);
    // Ben goes offline on a branch of his own and sets the name there; Ana sets it on main meanwhile.
    let restored = Branch::From(ben.main().heads().clone());
    let set = setting(&ben, name(), 2);
    let started = ben
        .make_on(HIM, 0, &restored, Primitives(vec![set]), &AllowAll)
        .expect("nothing holds what it touches")
        .clone();
    let offline = Branch::Id(started.id);
    let set = setting(&ana, name(), 3);
    make(&mut ana, HER, vec![set]);
    pass_on(&ben, &mut ana);
    pass_on(&ana, &mut ben);

    // Ana's undo on main is not refused by Ben's set on his branch, and leaves his branch as it was.
    undo(&mut ana, HER).expect("Ben's set is on his branch, not on main");
    assert_eq!(name_on(&mut ana, &Branch::Main), Some(Value::Integer(1)));
    assert_eq!(name_on(&mut ana, &offline), Some(Value::Integer(2)));
    assert_eq!(ana.stacks(&offline, HIM, BEN).undo, [started.id]);
    assert_eq!(
        ana.stacks(&offline, HER, ANA).undo.len(),
        1,
        "her set before the branch, not those after"
    );

    // Ben's undo on his branch is not refused by Ana's set on main, and leaves main as it was.
    pass_on(&ana, &mut ben);
    let main_before = ben.main().content().clone();
    let her_stacks = stacks(&mut ben, HER, ANA);
    ben.undo(HIM, 0, &offline, &AllowAll)
        .expect("Ana's set is on main, not on his branch");
    assert_eq!(name_on(&mut ben, &offline), Some(Value::Integer(1)));
    assert_eq!(ben.main().content(), &main_before);
    assert_eq!(stacks(&mut ben, HER, ANA), her_stacks);
    assert!(stacks(&mut ben, HIM, BEN).undo.is_empty(), "Ben did nothing on main");
}
