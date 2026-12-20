use claudia_core::replication::{AllowAll, AuthorId, OpeningId, Primitives, Replica, VersionVector};

use super::*;

/// The version vectors of a replica that made the creating step and `more` steps after it.
fn made(more: usize) -> VersionVector {
    let mut replica = Replica::new(OpeningId::from_random(3));
    replica
        .create(AuthorId(3), 0, Primitives::default(), &AllowAll)
        .unwrap();
    for _ in 0..more {
        replica.make(AuthorId(3), 0, Primitives::default(), &AllowAll).unwrap();
    }
    replica.history().version_vector().clone()
}

fn of(replica: u8, steps: VersionVector, locks: VersionVector) -> Acknowledgement {
    Acknowledgement {
        replica: [replica; 8],
        steps,
        locks,
    }
}

#[test]
fn one_that_holds_the_kept_replaces_it_and_one_it_holds_is_not_news() {
    let mut known = Acknowledgements::default();
    assert!(known.keep(of(1, made(0), VersionVector::default())));
    assert!(known.keep(of(1, made(2), VersionVector::default())), "says more");
    assert_eq!(known.all(), [of(1, made(2), VersionVector::default())]);
    assert!(!known.keep(of(1, made(1), VersionVector::default())), "said already");
    assert!(!known.keep(of(1, made(2), VersionVector::default())), "the same");
}

/// Two from one replica that do not hold each other are both kept: pruning asks that every one holds (D3162).
#[test]
fn one_that_does_not_hold_the_kept_of_its_replica_is_dropped_and_replicas_are_apart() {
    let mut known = Acknowledgements::default();
    assert!(known.keep(of(1, made(2), VersionVector::default())));
    assert!(
        !known.keep(of(1, VersionVector::default(), made(0))),
        "a replica's acknowledgements only grow: one beside the kept is not believed"
    );
    assert!(known.keep(of(2, made(0), VersionVector::default())), "another replica");
    assert_eq!(known.all().len(), 2);
}

#[test]
fn no_more_replicas_than_the_limit_are_kept() {
    let mut known = Acknowledgements::default();
    for replica in 0..ACKNOWLEDGED_REPLICAS {
        let replica = u64::try_from(replica).unwrap().to_be_bytes();
        assert!(known.keep(Acknowledgement {
            replica,
            ..of(0, made(0), VersionVector::default())
        }));
    }
    let one_more = Acknowledgement {
        replica: u64::MAX.to_be_bytes(),
        ..of(0, made(0), VersionVector::default())
    };
    assert!(!known.keep(one_more), "dropped");
    assert!(
        known.keep(of(0, made(1), VersionVector::default())),
        "a replica kept still says more"
    );
    assert_eq!(known.all().len(), ACKNOWLEDGED_REPLICAS);
}

#[test]
fn its_own_after_a_release_waits_until_five_seconds_after_the_last() {
    let at = |wall_seconds| HostNow { wall_seconds };
    let mut known = Acknowledgements::default();
    assert!(known.release_taken_in(at(10)), "none sent yet");
    known.own_sent(at(10));
    assert_eq!(known.deadline(), None, "nothing due");
    assert!(!known.release_taken_in(at(12)));
    assert_eq!(known.deadline(), Some(at(15)));
    assert!(!known.is_own_due(at(14)));
    assert!(known.is_own_due(at(15)));
}
