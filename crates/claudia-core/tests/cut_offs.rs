//! What comes after a cut-off is kept and not applied, on every device alike, whenever the cut-off came (D3197, D3268).

mod document;

use std::collections::{BTreeMap, BTreeSet};

use claudia_core::replication::{
    AllowAll, AuthorId, Branch, CountedPart, CutOff, Dot, DotRange, Key, LockEntry, OpeningId, Pending, Primitive,
    Primitives, Replica, Rights, Sequence, Step, WithCutOffs,
};

const ANA: OpeningId = OpeningId::from_random(0xa11a);
const BEN: OpeningId = OpeningId::from_random(0xbe11);
/// Ben's replica opened again.
const BEN_AGAIN: OpeningId = OpeningId::from_random(0xbe12);
const HER: AuthorId = AuthorId(1);
const HIM: AuthorId = AuthorId(2);

fn body() -> Key {
    Key::of_document("body")
}

fn text(replica: &Replica) -> String {
    replica.content().text(&body()).map_or_default(Sequence::text)
}

/// `author` types `typed` at the end of `replica`'s text.
fn types(replica: &mut Replica, author: AuthorId, typed: &str) -> Step<Primitives> {
    let end = text(replica).chars().count().checked_sub(1);
    let after = end.and_then(|end| replica.content().text(&body())?.id_at(end));
    let insert = Primitive::Insert {
        sequence: body(),
        after,
        text: typed.to_owned(),
    };
    let made = replica.make(author, 0, Primitives(vec![insert]), &AllowAll);
    made.map_or_else(|_| unreachable!("nothing is held"), Step::clone)
}

fn passes_on(from: &Replica, to: &mut Replica, rights: &impl Rights<Primitives>) {
    for step in from.history().steps() {
        let Ok(_) = to.receive(step.clone(), rights);
    }
    for entry in from.lock_entries() {
        let Ok(_) = to.receive_lock(entry.clone(), rights);
    }
}

/// The cut-off of Ben that names, for each opening, the last step and lock entry that count.
fn ben_until(last: &[(OpeningId, u64, u64)], begun_after_return: &[OpeningId]) -> CutOff {
    let named = |&(opening, step, lock): &(OpeningId, u64, u64)| {
        let part = CountedPart {
            last_step: step,
            locks_after: 0,
            last_lock: lock,
        };
        (opening, part)
    };
    CutOff {
        author: HIM,
        counted: last.iter().map(named).collect::<BTreeMap<_, _>>(),
        begun_after_return: begun_after_return.iter().copied().collect::<BTreeSet<_>>(),
    }
}

/// Lets nobody write but Ana, as once Ben is removed.
struct OnlyAna;

impl Rights<Primitives> for OnlyAna {
    fn allows(&self, step: &Step<Primitives>) -> bool {
        step.author != HIM
    }

    fn allows_lock(&self, entry: &LockEntry) -> bool {
        entry.author != HIM
    }
}

fn only(cut_off: CutOff) -> WithCutOffs<OnlyAna> {
    WithCutOffs::new(vec![cut_off], OnlyAna)
}

/// Ana's "Hello" with Ben's " one" and " more" after it, on Ana's replica, and Ben's two steps.
fn hello_one_more() -> (Replica, [Step<Primitives>; 2]) {
    let (mut ana, mut ben) = (document::replica(ANA), document::replica(BEN));
    types(&mut ana, HER, "Hello");
    passes_on(&ana, &mut ben, &AllowAll);
    let steps = [types(&mut ben, HIM, " one"), types(&mut ben, HIM, " more")];
    passes_on(&ben, &mut ana, &AllowAll);
    assert_eq!(text(&ana), "Hello one more");
    (ana, steps)
}

/// Must not break: E18.9. The key risk of removing somebody: Ben's last words reached one device and not the one that removed
/// him, and the two differ for good.
#[test]
fn must_not_break_what_comes_after_a_cut_off_goes_and_the_rest_stays() {
    let (mut ana, [one, more]) = hello_one_more();
    types(&mut ana, HER, "!");
    let cut_offs = only(ben_until(&[(BEN, one.last().counter, 0)], &[]));
    assert!(ana.judge_again(&cut_offs));
    assert_eq!(text(&ana), "Hello one!");
    assert!(ana.history().is_refused(more.id));
    assert_eq!(ana.history().steps().len(), 5, "it is kept, to be passed on");
    // On a device that hears of the cut-off first, and when the cut-off changes.
    let mut carol = document::replica(OpeningId::from_random(0xca11));
    passes_on(&ana, &mut carol, &cut_offs);
    assert_eq!(carol.content(), ana.content());
    assert!(ana.judge_again(&AllowAll));
    assert_eq!(text(&ana), "Hello one more!");
}

/// The last step may be named by its first dot, its id, or by its last.
#[test]
fn a_cut_off_names_a_step_by_any_of_its_dots() {
    let (mut ana, [one, _]) = hello_one_more();
    for counter in one.id.counter..=one.last().counter {
        ana.judge_again(&only(ben_until(&[(BEN, counter, 0)], &[])));
        assert_eq!(text(&ana), "Hello one");
    }
    ana.judge_again(&only(ben_until(&[(BEN, 0, 0)], &[])));
    assert_eq!(text(&ana), "Hello");
}

#[test]
fn an_opening_that_is_not_named_counts_from_nothing_unless_it_was_begun_since() {
    let (mut ana, [_, more]) = hello_one_more();
    let mut ben = document::replica(BEN_AGAIN);
    passes_on(&ana, &mut ben, &AllowAll);
    types(&mut ben, HIM, " again");
    passes_on(&ben, &mut ana, &AllowAll);
    let last = more.last().counter;
    ana.judge_again(&only(ben_until(&[(BEN, last, 0)], &[])));
    assert_eq!(text(&ana), "Hello one more");
    ana.judge_again(&WithCutOffs::new(
        vec![ben_until(&[(BEN, last, 0)], &[BEN_AGAIN])],
        AllowAll,
    ));
    assert_eq!(text(&ana), "Hello one more again");
    // Whether what they write since counts is for the rights check behind: not before they are confirmed again.
    ana.judge_again(&only(ben_until(&[(BEN, last, 0)], &[BEN_AGAIN])));
    assert_eq!(text(&ana), "Hello one more");
    // Removed again, by somebody who knew nothing of the last opening: every cut-off counts, in whatever order.
    let again = ben_until(&[(BEN, last, 0)], &[]);
    let first = ben_until(&[(BEN, last, 0)], &[BEN_AGAIN]);
    for cut_offs in [[first.clone(), again.clone()], [again, first]] {
        ana.judge_again(&WithCutOffs::new(cut_offs.to_vec(), AllowAll));
        assert_eq!(text(&ana), "Hello one more");
    }
}

#[test]
fn of_two_cut_offs_at_once_what_both_let_count_does() {
    let (mut ana, [one, more]) = hello_one_more();
    let at = |step: &Step<Primitives>| ben_until(&[(BEN, step.last().counter, 0)], &[]);
    ana.judge_again(&WithCutOffs::new(vec![at(&more), at(&one)], OnlyAna));
    assert_eq!(text(&ana), "Hello one");
}

#[test]
fn a_cut_off_of_one_author_leaves_the_others() {
    let (mut ana, [_, more]) = hello_one_more();
    let cut_off = CutOff {
        author: AuthorId(3),
        ..ben_until(&[], &[])
    };
    assert!(!ana.judge_again(&WithCutOffs::new(vec![cut_off], AllowAll)));
    assert!(!ana.history().is_refused(more.id));
}

/// The dots of `step`, as a claim holds them.
fn holding(step: &Step<Primitives>) -> Vec<DotRange> {
    vec![DotRange {
        opening: step.id.opening,
        first: step.id.counter,
        last: step.last().counter,
    }]
}

/// Ben held "Hello" when he was removed: Ana's word in it was hidden behind his claim, and shows from then on.
#[test]
fn a_cut_off_ends_the_claims_the_author_had_not_released() {
    let (mut ana, mut ben) = (document::replica(ANA), document::replica(BEN));
    let hello = types(&mut ana, HER, "Hello");
    passes_on(&ana, &mut ben, &AllowAll);
    let Ok(claim) = ben.claim(HIM, 0, &Branch::Main, holding(&hello)) else {
        unreachable!("nobody holds it");
    };
    let claim: LockEntry = claim.clone();
    let bye = types(&mut ana, HER, " Bye");
    passes_on(&ben, &mut ana, &AllowAll);
    let hidden = BTreeMap::from([(bye.id, Pending::Hidden { claim: claim.id })]);
    assert_eq!((text(&ana).as_str(), ana.main().pending()), ("Hello", hidden.clone()));

    let cut_offs = only(ben_until(&[(BEN, 0, claim.id.counter)], &[]));
    assert!(ana.judge_again(&cut_offs));
    assert_eq!(
        (text(&ana).as_str(), ana.main().pending()),
        ("Hello Bye", BTreeMap::new())
    );
    assert_eq!(ana.claims(&Branch::Main), [] as [&LockEntry; 0]);
    assert_eq!(ana.unreleased_claims(), [] as [Dot; 0]);
    assert!(!ana.judge_again(&cut_offs), "nothing changed");
    // His release after the cut-off changes nothing; one that counts makes it a claim released.
    let Ok(released) = ben.release(HIM, 0, claim.id) else {
        unreachable!("he holds it");
    };
    let released = released.clone();
    let mut later = ana.clone();
    let Ok(_) = later.receive_lock(released.clone(), &cut_offs);
    assert_eq!(later.main().pending(), BTreeMap::new());
    let counting = only(ben_until(&[(BEN, 0, released.id.counter)], &[]));
    let Ok(_) = ana.receive_lock(released.clone(), &counting);
    later.judge_again(&counting);
    let after = Pending::After {
        claim: claim.id,
        lamport: released.lamport + 1,
    };
    for replica in [&ana, &later] {
        assert_eq!(replica.main().pending(), BTreeMap::from([(bye.id, after)]));
    }
}

/// The claim ended with the cut-off, for good: a release that comes weeks later, from Ben's next opening or from the owner,
/// must not make what the others wrote since count as written after it.
#[test]
fn a_later_release_does_not_bring_back_a_claim_that_ended() {
    let (mut ana, mut ben) = (document::replica(ANA), document::replica(BEN));
    let hello = types(&mut ana, HER, "Hello");
    passes_on(&ana, &mut ben, &AllowAll);
    let Ok(claim) = ben.claim(HIM, 0, &Branch::Main, holding(&hello)) else {
        unreachable!("nobody holds it");
    };
    let claim = claim.id;
    types(&mut ana, HER, " Bye");
    let mut again = document::replica(BEN_AGAIN);
    passes_on(&ben, &mut again, &AllowAll);
    for (replica, author) in [(&mut again, HIM), (&mut ana, HER)] {
        if author == HER {
            passes_on(&ben, replica, &AllowAll);
        }
        assert!(replica.release(author, 0, claim).is_ok());
    }
    passes_on(&again, &mut ana, &AllowAll);
    assert_ne!(ana.main().pending(), BTreeMap::new());
    let cut_off = ben_until(&[(BEN, 0, claim.counter)], &[BEN_AGAIN]);
    assert!(ana.judge_again(&WithCutOffs::new(vec![cut_off], AllowAll)));
    assert_eq!(ana.main().pending(), BTreeMap::new());
}

/// What Ben claimed before he was confirmed never held anything (D3209), and doesn't once he is cut off.
#[test]
fn claims_from_before_an_author_counted_stay_without_effect() {
    let (mut ana, mut ben) = (document::replica(ANA), document::replica(BEN));
    let hello = types(&mut ana, HER, "Hello");
    passes_on(&ana, &mut ben, &AllowAll);
    let Ok(claim) = ben.claim(HIM, 0, &Branch::Main, holding(&hello)) else {
        unreachable!("nobody holds it");
    };
    let claim = claim.id;
    assert!(ben.release(HIM, 0, claim).is_ok());
    let bye = types(&mut ana, HER, " Bye");
    passes_on(&ben, &mut ana, &AllowAll);
    for (locks_after, pending) in [(0, vec![bye.id]), (1, vec![]), (2, vec![])] {
        let mut cut_off = ben_until(&[(BEN, 0, 2)], &[]);
        cut_off.counted.entry(BEN).or_default().locks_after = locks_after;
        ana.judge_again(&only(cut_off));
        assert_eq!(ana.main().pending().into_keys().collect::<Vec<_>>(), pending);
    }
}
