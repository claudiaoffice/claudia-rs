//! Every other way a step or lock entry is made refuses one over a limit too (D3163, D3078): a merge, a redo and a
//! release, each after more heads than the limit.

use claudia_core::replication::{AllowAll, Branch, DotRange, MakeError, Primitives, UndoError};
use claudia_core::storage::{OverLimit, PARENTS_LIMIT};

use super::making::receive_heads;
use super::{ANA, AUTHOR, document, dot, typing, words};

#[test]
fn a_merge_after_more_heads_than_the_limit_is_never_made() {
    let mut ana = document::replica(ANA);
    ana.make(AUTHOR, 0, typing(None, "a"), &AllowAll).unwrap();
    let started = ana
        .make_on(
            AUTHOR,
            0,
            &Branch::From(std::collections::BTreeSet::from([dot(ANA, 1)])),
            typing(Some(dot(ANA, 1)), "b"),
            &AllowAll,
        )
        .unwrap()
        .id;
    receive_heads(&mut ana, PARENTS_LIMIT - 1);

    let merged = ana
        .merge(
            AUTHOR,
            0,
            &Branch::Main,
            &[Branch::Id(started)],
            Primitives::default(),
            &AllowAll,
        )
        .map(|_| ());

    assert_eq!(merged, Err(MakeError::Limit(OverLimit::Parents(PARENTS_LIMIT + 1))));
    assert_eq!(words(&ana), "a");
}

#[test]
fn a_redo_after_more_heads_than_the_limit_is_never_made() {
    let mut ana = document::replica(ANA);
    ana.make(AUTHOR, 0, typing(None, "a"), &AllowAll).unwrap();
    ana.undo(AUTHOR, 0, &Branch::Main, &AllowAll).unwrap();
    receive_heads(&mut ana, PARENTS_LIMIT);

    let redone = ana.redo(AUTHOR, 0, &Branch::Main, &AllowAll).map(|_| ());

    assert_eq!(redone, Err(UndoError::Limit(OverLimit::Parents(PARENTS_LIMIT + 1))));
    assert_eq!(words(&ana), "");
}

#[test]
fn a_release_after_more_heads_than_the_limit_is_never_made() {
    let mut ana = document::replica(ANA);
    ana.make(AUTHOR, 0, typing(None, "a"), &AllowAll).unwrap();
    let claim = ana
        .claim(AUTHOR, 0, &Branch::Main, vec![DotRange::of(dot(ANA, 1))])
        .unwrap()
        .id;
    receive_heads(&mut ana, PARENTS_LIMIT);

    let released = ana.release(AUTHOR, 0, claim).map(|_| ());

    assert_eq!(released, Err(MakeError::Limit(OverLimit::Parents(PARENTS_LIMIT + 1))));
    assert_eq!(ana.claims(&Branch::Main).len(), 1, "the claim still holds");
}
