//! Branches, case by case (D3036; P2P design, decisions 13, 20 and 21): restoring a checkpoint, making steps on a
//! branch, switching, merging, and offline work. core.md's behaviours: nothing is lost, no id changes, switching
//! back and forth loses nothing.

mod document;

use std::collections::BTreeSet;

use claudia_core::replication::{
    AllowAll, AuthorId, Branch, Dot, Key, OpeningId, Primitive, Primitives, Replica, Step,
};

const ANA: OpeningId = OpeningId::from_random(0xa11a);
const BEN: OpeningId = OpeningId::from_random(0xbe11);
const AUTHOR: AuthorId = AuthorId(7);

fn body() -> Key {
    Key::of_document("body")
}

/// The text of `branch` on `replica`.
fn text(replica: &mut Replica, branch: &Branch) -> String {
    replica
        .branch(branch)
        .content()
        .text(&body())
        .map_or_default(claudia_core::replication::Sequence::text)
}

/// Types `typed` at the end of the text of `branch`.
#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, where a held part is the failure wanted"
)]
fn type_on(replica: &mut Replica, branch: &Branch, typed: &str) -> Step<Primitives> {
    let after = replica
        .branch(branch)
        .content()
        .text(&body())
        .and_then(|text| text.id_at(text.len().checked_sub(1)?));
    let insert = Primitive::Insert {
        sequence: body(),
        after,
        text: typed.to_owned(),
    };
    let step = replica
        .make_on(AUTHOR, 0, branch, Primitives(vec![insert]), &AllowAll)
        .expect("nothing holds what it touches");
    step.clone()
}

/// `to` receives every step `from` has.
fn pass_on(from: &Replica, to: &mut Replica) {
    for step in from.history().steps().to_vec() {
        let Ok(_) = to.receive(step, &AllowAll);
    }
}

/// Ana's replica with "ab" typed on main, the checkpoint after it, and "cd" typed after that.
fn checkpointed() -> (Replica, BTreeSet<Dot>) {
    let mut ana = document::replica(ANA);
    type_on(&mut ana, &Branch::Main, "ab");
    let checkpoint = ana.main().heads().clone();
    type_on(&mut ana, &Branch::Main, "cd");
    (ana, checkpoint)
}

#[test]
fn restoring_a_checkpoint_shows_what_it_had_seen_and_makes_no_step() {
    let (mut ana, checkpoint) = checkpointed();
    let restored = Branch::From(checkpoint);
    assert_eq!(text(&mut ana, &restored), "ab");
    assert_eq!(ana.history().steps().len(), 3, "the creating step and two typed");
    assert_eq!(text(&mut ana, &Branch::Main), "abcd");
}

#[test]
fn the_first_step_on_a_restored_checkpoint_starts_a_branch_named_by_it() {
    let (mut ana, checkpoint) = checkpointed();
    let step = type_on(&mut ana, &Branch::From(checkpoint.clone()), "x");
    assert_eq!(step.branch, step.id);
    assert_eq!(step.parents.into_iter().collect::<BTreeSet<_>>(), checkpoint);
    let branch = Branch::Id(step.id);
    assert_eq!(text(&mut ana, &branch), "abx");
    assert_eq!(ana.branch(&branch).heads(), &BTreeSet::from([step.id]));
    type_on(&mut ana, &branch, "y");
    assert_eq!(text(&mut ana, &branch), "abxy");
    assert_eq!(text(&mut ana, &Branch::Main), "abcd");
}

#[test]
fn switching_back_and_forth_loses_nothing_and_changes_no_id() {
    let (mut ana, checkpoint) = checkpointed();
    let branch = Branch::Id(type_on(&mut ana, &Branch::From(checkpoint), "x").id);
    let ids_on_main: Vec<_> = ana.content().text(&body()).map_or_default(ids);
    // One device makes steps on both, one after the other: its steps on one branch stay out of the other.
    for round in 0..3 {
        type_on(&mut ana, &Branch::Main, &round.to_string());
        type_on(&mut ana, &branch, "y");
    }
    assert_eq!(text(&mut ana, &Branch::Main), "abcd012");
    assert_eq!(text(&mut ana, &branch), "abxyyy");
    let main_ids = ana.content().text(&body()).map_or_default(ids);
    assert_eq!(main_ids[..ids_on_main.len()], ids_on_main[..]);
    let branch_ids = ana.branch(&branch).content().text(&body()).map_or_default(ids);
    assert_eq!(branch_ids[..2], ids_on_main[..2]);
}

fn ids(text: &claudia_core::replication::Sequence<char>) -> Vec<Dot> {
    (0..text.len()).filter_map(|at| text.id_at(at)).collect()
}

#[test]
fn every_replica_holds_the_same_branches() {
    let (mut ana, checkpoint) = checkpointed();
    let branch = Branch::Id(type_on(&mut ana, &Branch::From(checkpoint), "x").id);
    type_on(&mut ana, &branch, "y");
    let mut ben = document::replica(BEN);
    pass_on(&ana, &mut ben);
    assert_eq!(text(&mut ben, &branch), "abxy");
    assert_eq!(ben.branch(&branch).heads(), ana.branch(&branch).heads());
    assert_eq!(ben.content(), ana.content());
    // Ben keeps the branch up to date from when he first read it.
    type_on(&mut ana, &branch, "z");
    pass_on(&ana, &mut ben);
    assert_eq!(text(&mut ben, &branch), "abxyz");
}

#[test]
fn a_merge_is_one_step_after_the_heads_of_both_and_the_branch_left_stays() {
    let (mut ana, checkpoint) = checkpointed();
    let branch = Branch::Id(type_on(&mut ana, &Branch::From(checkpoint), "x").id);
    let mut heads = ana.main().heads().clone();
    heads.extend(ana.branch(&branch).heads());
    let steps = ana.history().steps().len();
    let merge = ana
        .merge(
            AUTHOR,
            0,
            &Branch::Main,
            std::slice::from_ref(&branch),
            Primitives(vec![]),
            &AllowAll,
        )
        .expect("nothing holds what it touches");
    assert_eq!(
        merge.branch,
        document::creating_step().id,
        "main is named by the creating step"
    );
    assert_eq!(merge.parents.iter().copied().collect::<BTreeSet<_>>(), heads);
    assert_eq!(ana.history().steps().len(), steps + 1);
    let merged = text(&mut ana, &Branch::Main);
    assert!(merged == "abxcd" || merged == "abcdx", "{merged}");
    assert_eq!(text(&mut ana, &branch), "abx");
    let mut ben = document::replica(BEN);
    pass_on(&ana, &mut ben);
    assert_eq!(ben.content(), ana.content());
}

/// P2P design, decision 13, as D3027 reads it: the host puts work done without a peer on a branch of its own; when
/// the device meets the others, who went on meanwhile, the branch is merged by one step (the slice's stand-in for the
/// offer), and nobody's work is lost.
#[test]
fn offline_work_on_a_branch_is_merged_by_one_step_when_others_went_on() {
    let mut ana = document::replica(ANA);
    type_on(&mut ana, &Branch::Main, "ab");
    let mut ben = document::replica(BEN);
    pass_on(&ana, &mut ben);
    let offline = Branch::From(ana.main().heads().clone());
    let offline = Branch::Id(type_on(&mut ana, &offline, "x").id);
    type_on(&mut ben, &Branch::Main, "y");
    pass_on(&ben, &mut ana);
    assert_eq!(text(&mut ana, &Branch::Main), "aby");
    ana.merge(AUTHOR, 0, &Branch::Main, &[offline], Primitives(vec![]), &AllowAll)
        .expect("nothing holds what it touches");
    pass_on(&ana, &mut ben);
    let merged = text(&mut ben, &Branch::Main);
    assert!(merged == "abxy" || merged == "abyx", "{merged}");
    assert_eq!(ben.content(), ana.content());
}

/// The story's acceptance (P2P design, decision 13, as D3027 reads it): a replica that was offline merges its work
/// back as a branch, or joins main when nobody else went on. The host puts the work done without a peer on a branch
/// from main's heads; when the device meets the others again, it asks whether main went on meanwhile.
#[test]
fn a_replica_that_was_offline_merges_its_work_back_as_a_branch_or_joins_main_when_nobody_else_went_on() {
    for others_went_on in [false, true] {
        let mut ana = document::replica(ANA);
        type_on(&mut ana, &Branch::Main, "ab");
        let mut ben = document::replica(BEN);
        pass_on(&ana, &mut ben);
        let offline = Branch::From(ana.main().heads().clone());
        let offline = Branch::Id(type_on(&mut ana, &offline, "x").id);
        if others_went_on {
            type_on(&mut ben, &Branch::Main, "y");
        }
        pass_on(&ben, &mut ana);
        assert_eq!(ana.went_on(&offline, &Branch::Main), others_went_on);
        assert!(ana.went_on(&Branch::Main, &offline));
        if others_went_on {
            // A branch: offered for merging (M9); both stay as they were until then.
            assert_eq!(text(&mut ana, &offline), "abx");
            assert_eq!(text(&mut ana, &Branch::Main), "aby");
        }
        ana.merge(
            AUTHOR,
            0,
            &Branch::Main,
            std::slice::from_ref(&offline),
            Primitives(vec![]),
            &AllowAll,
        )
        .expect("nothing holds what it touches");
        assert!(!ana.went_on(&Branch::Main, &offline));
        let merged = text(&mut ana, &Branch::Main);
        if others_went_on {
            assert!(merged == "abxy" || merged == "abyx", "{merged}");
        } else {
            // Joining main: main holds what the offline work had, and nothing else.
            assert_eq!(merged, text(&mut ana, &offline));
        }
        pass_on(&ana, &mut ben);
        assert_eq!(ben.content(), ana.content());
    }
}

/// A merge refused by the rights check (D3042) brings nothing in, nor do the steps made after it.
#[test]
fn a_refused_merge_brings_nothing_in() {
    let (mut ana, checkpoint) = checkpointed();
    let branch = Branch::Id(type_on(&mut ana, &Branch::From(checkpoint), "x").id);
    ana.merge(READER, 0, &Branch::Main, &[branch], Primitives(vec![]), &RefuseReaders)
        .expect("nothing holds what it touches");
    assert_eq!(text(&mut ana, &Branch::Main), "abcd");
    type_on(&mut ana, &Branch::Main, "e");
    assert_eq!(text(&mut ana, &Branch::Main), "abcde");
    let mut ben = document::replica(BEN);
    for step in ana.history().steps().to_vec() {
        let Ok(_) = ben.receive(step, &RefuseReaders);
    }
    assert_eq!(ben.content(), ana.content());
}

const READER: AuthorId = AuthorId(8);

struct RefuseReaders;

impl claudia_core::replication::Rights<Primitives> for RefuseReaders {
    fn allows(&self, step: &Step<Primitives>) -> bool {
        step.author != READER
    }

    fn allows_lock(&self, _entry: &claudia_core::replication::LockEntry) -> bool {
        true
    }
}

#[test]
fn a_branch_named_before_its_steps_arrive_takes_them_in_when_they_do() {
    let (mut ana, checkpoint) = checkpointed();
    let branch = Branch::Id(type_on(&mut ana, &Branch::From(checkpoint), "x").id);
    let mut ben = document::replica(BEN);
    assert_eq!(text(&mut ben, &branch), "");
    pass_on(&ana, &mut ben);
    assert_eq!(text(&mut ben, &branch), "abx");
}
