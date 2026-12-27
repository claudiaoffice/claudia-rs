//! Removals that cross someone's work (D3036, D3030, D3034; P2P design, decisions 12 and 14): computed alike by every
//! replica, held out of the branch, and put on a branch of their own, named by the removal's id.

mod document;

use std::collections::{BTreeMap, BTreeSet};

use claudia_core::replication::{
    AllowAll, AuthorId, Branch, Dot, DotRange, Key, OpeningId, PARAGRAPH_BREAK, Primitive, Primitives, Replica, Rights,
    Step, Value,
};

const ANA: OpeningId = OpeningId::from_random(0xa11a);
const BEN: OpeningId = OpeningId::from_random(0xbe11);
const AUTHOR: AuthorId = AuthorId(7);
const READER: AuthorId = AuthorId(8);
/// The table whose rows the tests remove.
const TABLE: Dot = Dot {
    opening: OpeningId::from_random(0x7ab1e),
    counter: 1,
};
/// The first row Ana inserts, and the second.
const ROW: Dot = Dot {
    opening: ANA,
    counter: 1,
};
const OTHER_ROW: Dot = Dot {
    opening: ANA,
    counter: 2,
};

fn rows() -> Key {
    Key::of(TABLE, "rows")
}

#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, where a held part is the failure wanted"
)]
fn make_on(replica: &mut Replica, branch: &Branch, primitives: Vec<Primitive>) -> Step<Primitives> {
    let step = replica
        .make_on(AUTHOR, 0, branch, Primitives(primitives), &AllowAll)
        .expect("nothing holds what it touches");
    step.clone()
}

fn make(replica: &mut Replica, primitives: Vec<Primitive>) -> Step<Primitives> {
    make_on(replica, &Branch::Main, primitives)
}

fn remove(row: Dot) -> Primitive {
    Primitive::DeleteIds {
        sequence: rows(),
        ranges: vec![DotRange {
            opening: row.opening,
            first: row.counter,
            last: row.counter,
        }],
    }
}

/// Writing in a row: a register of it, such as a cell.
fn write_in(replica: &Replica, row: Dot) -> Primitive {
    let key = Key::of(row, "cell");
    replica.content().registers().setting(key, Some(Value::Integer(5)))
}

/// `to` receives every step `from` has, refusing the reader's.
fn pass_on(from: &Replica, to: &mut Replica) {
    for step in from.history().steps().to_vec() {
        let Ok(_) = to.receive(step, &RefuseReaders);
    }
}

struct RefuseReaders;

impl Rights<Primitives> for RefuseReaders {
    fn allows(&self, step: &Step<Primitives>) -> bool {
        step.author != READER
    }

    fn allows_lock(&self, _entry: &claudia_core::replication::LockEntry) -> bool {
        true
    }
}

/// Ana's replica with two rows, and Ben's, which has them too.
fn two_rows() -> (Replica, Replica) {
    let mut ana = document::replica(ANA);
    make(
        &mut ana,
        vec![Primitive::InsertIds {
            sequence: rows(),
            after: None,
            count: 2,
        }],
    );
    let mut ben = document::replica(BEN);
    pass_on(&ana, &mut ben);
    (ana, ben)
}

fn meet(one: &mut Replica, other: &mut Replica) {
    pass_on(one, other);
    pass_on(other, one);
}

fn row_count(replica: &mut Replica, branch: &Branch) -> usize {
    replica
        .branch(branch)
        .content()
        .id_list(&rows())
        .map_or(0, claudia_core::replication::Sequence::len)
}

fn crossings(replica: &Replica) -> BTreeMap<Dot, BTreeSet<Dot>> {
    replica.main().crossings().clone()
}

#[test]
fn a_row_removed_while_someone_writes_in_it_stays_and_the_removal_goes_to_a_branch() {
    let (mut ana, mut ben) = two_rows();
    let removal = make(&mut ana, vec![remove(ROW)]);
    let primitive = write_in(&ben, ROW);
    let writing = make(&mut ben, vec![primitive]);
    assert_eq!(row_count(&mut ana, &Branch::Main), 1);
    // Ana applied her removal before Ben's writing came; Ben gets the removal after his writing.
    meet(&mut ana, &mut ben);
    for replica in [&mut ana, &mut ben] {
        assert_eq!(row_count(replica, &Branch::Main), 2);
        assert_eq!(
            crossings(replica),
            BTreeMap::from([(removal.id, BTreeSet::from([writing.id]))])
        );
        let branch = Branch::after(&removal);
        assert_eq!(row_count(replica, &branch), 1);
        assert!(replica.branch(&branch).crossings().is_empty());
        assert_eq!(
            replica
                .branch(&branch)
                .content()
                .registers()
                .value(&Key::of(ROW, "cell")),
            None
        );
    }
    assert_eq!(ana.content(), ben.content());
}

#[test]
fn a_removal_crossing_a_new_use_goes_to_a_branch() {
    let (mut ana, mut ben) = two_rows();
    let removal = make(&mut ana, vec![remove(ROW)]);
    let primitive = ben
        .content()
        .registers()
        .setting(Key::of(TABLE, "total-of"), Some(Value::Id(ROW)));
    let using = make(&mut ben, vec![primitive]);
    meet(&mut ana, &mut ben);
    assert_eq!(row_count(&mut ana, &Branch::Main), 2);
    assert_eq!(
        crossings(&ben),
        BTreeMap::from([(removal.id, BTreeSet::from([using.id]))])
    );
}

#[test]
fn a_removal_that_saw_the_work_crosses_nothing() {
    let (mut ana, mut ben) = two_rows();
    let primitive = write_in(&ben, ROW);
    make(&mut ben, vec![primitive]);
    pass_on(&ben, &mut ana);
    make(&mut ana, vec![remove(ROW)]);
    meet(&mut ana, &mut ben);
    assert!(crossings(&ben).is_empty());
    assert_eq!(row_count(&mut ben, &Branch::Main), 1);
}

#[test]
fn two_removals_of_one_row_at_once_cross_nothing() {
    let (mut ana, mut ben) = two_rows();
    make(&mut ana, vec![remove(ROW)]);
    make(&mut ben, vec![remove(ROW)]);
    meet(&mut ana, &mut ben);
    assert!(crossings(&ana).is_empty());
    assert_eq!(row_count(&mut ana, &Branch::Main), 1);
}

#[test]
fn work_that_was_refused_is_not_crossed() {
    let (mut ana, mut ben) = two_rows();
    make(&mut ana, vec![remove(ROW)]);
    let primitive = write_in(&ben, ROW);
    ben.make(READER, 0, Primitives(vec![primitive]), &RefuseReaders)
        .expect("nothing holds what it touches");
    meet(&mut ana, &mut ben);
    assert!(crossings(&ben).is_empty());
    assert_eq!(row_count(&mut ben, &Branch::Main), 1);
}

/// D3034: deleting characters is no removal. Joining two paragraphs while someone sets a property of the second
/// deletes its break; the property stays on the tombstone, and no branch is made.
#[test]
fn joining_paragraphs_while_someone_sets_one_is_no_crossing() {
    let mut ana = document::replica(ANA);
    let body = Key::of_document("body");
    let typed = make(
        &mut ana,
        vec![Primitive::Insert {
            sequence: body.clone(),
            after: None,
            text: format!("a{PARAGRAPH_BREAK}b"),
        }],
    );
    let paragraph_break = Dot {
        opening: ANA,
        counter: typed.id.counter + 1,
    };
    let mut ben = document::replica(BEN);
    pass_on(&ana, &mut ben);
    make(
        &mut ana,
        vec![Primitive::Delete {
            sequence: body.clone(),
            ranges: vec![DotRange {
                opening: ANA,
                first: paragraph_break.counter,
                last: paragraph_break.counter,
            }],
        }],
    );
    let primitive = write_in(&ben, paragraph_break);
    make(&mut ben, vec![primitive]);
    meet(&mut ana, &mut ben);
    assert!(crossings(&ana).is_empty());
    assert_eq!(
        ana.content().text(&body).map(claudia_core::replication::Sequence::text),
        Some("ab".to_owned())
    );
}

#[test]
fn later_steps_that_saw_the_removal_stay_where_they_were_made() {
    let (mut ana, mut ben) = two_rows();
    make(&mut ana, vec![remove(ROW)]);
    let primitive = write_in(&ana, OTHER_ROW);
    make(&mut ana, vec![primitive]);
    let primitive = write_in(&ben, ROW);
    make(&mut ben, vec![primitive]);
    meet(&mut ana, &mut ben);
    let registers = ben.content().registers();
    assert_eq!(registers.value(&Key::of(OTHER_ROW, "cell")), Some(&Value::Integer(5)));
    assert_eq!(registers.value(&Key::of(ROW, "cell")), Some(&Value::Integer(5)));
    assert_eq!(row_count(&mut ben, &Branch::Main), 2);
}

/// Decision 14: a removal is easy to repeat. Merging the removal's branch repeats it after the work it crossed.
#[test]
fn a_removal_is_merged_by_repeating_it_after_the_work() {
    let (mut ana, mut ben) = two_rows();
    let removal = make(&mut ana, vec![remove(ROW)]);
    let primitive = write_in(&ben, ROW);
    make(&mut ben, vec![primitive]);
    meet(&mut ana, &mut ben);
    let branch = Branch::after(&removal);
    ana.merge(
        AUTHOR,
        0,
        &Branch::Main,
        &[branch],
        Primitives(vec![remove(ROW)]),
        &AllowAll,
    )
    .expect("nothing holds what it touches");
    pass_on(&ana, &mut ben);
    assert_eq!(row_count(&mut ben, &Branch::Main), 1);
    assert_eq!(crossings(&ben).keys().copied().collect::<Vec<_>>(), [removal.id]);
}

/// The past that counts is the parents', not the opening's: one opening writes in a row on a branch, then removes the
/// row on main; merging the branch brings in work the removal had not seen.
#[test]
fn a_merge_that_brings_in_work_a_removal_had_not_seen_holds_the_removal_out() {
    let (mut ana, _) = two_rows();
    let checkpoint = Branch::From(ana.main().heads().clone());
    let primitive = write_in(&ana, ROW);
    let writing = make_on(&mut ana, &checkpoint, vec![primitive]);
    let removal = make(&mut ana, vec![remove(ROW)]);
    assert_eq!(row_count(&mut ana, &Branch::Main), 1);
    ana.merge(
        AUTHOR,
        0,
        &Branch::Main,
        &[Branch::Id(writing.id)],
        Primitives(vec![]),
        &AllowAll,
    )
    .expect("nothing holds what it touches");
    assert_eq!(row_count(&mut ana, &Branch::Main), 2);
    assert_eq!(
        crossings(&ana),
        BTreeMap::from([(removal.id, BTreeSet::from([writing.id]))])
    );
    let mut ben = document::replica(BEN);
    pass_on(&ana, &mut ben);
    assert_eq!(ben.content(), ana.content());
}

/// A removal that starts a branch, crossed on that branch when main is merged into it, is still held by the branch
/// from it: its past and itself, which no work it had not seen can enter.
#[test]
fn a_removal_crossed_on_the_branch_it_started_is_held_by_the_branch_from_it() {
    let (mut ana, mut ben) = two_rows();
    let checkpoint = Branch::From(ana.main().heads().clone());
    let removal = make_on(&mut ana, &checkpoint, vec![remove(ROW)]);
    let started = Branch::Id(removal.id);
    let primitive = write_in(&ben, ROW);
    let writing = make(&mut ben, vec![primitive]);
    pass_on(&ben, &mut ana);
    ana.merge(AUTHOR, 0, &started, &[Branch::Main], Primitives(vec![]), &AllowAll)
        .expect("nothing holds what it touches");
    assert_eq!(row_count(&mut ana, &started), 2);
    assert_eq!(
        ana.branch(&started).crossings(),
        &BTreeMap::from([(removal.id, BTreeSet::from([writing.id]))])
    );
    let held = Branch::after(&removal);
    assert_eq!(row_count(&mut ana, &held), 1);
    assert!(ana.branch(&held).crossings().is_empty());
}

#[test]
fn an_empty_range_removes_nothing() {
    let (mut ana, mut ben) = two_rows();
    let empty = Primitive::DeleteIds {
        sequence: rows(),
        ranges: vec![DotRange {
            opening: ANA,
            first: 2,
            last: 1,
        }],
    };
    make(&mut ana, vec![empty]);
    let primitive = write_in(&ben, ROW);
    make(&mut ben, vec![primitive]);
    meet(&mut ana, &mut ben);
    assert!(crossings(&ana).is_empty());
    assert_eq!(row_count(&mut ana, &Branch::Main), 2);
}
