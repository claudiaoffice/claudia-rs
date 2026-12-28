use claudia_core::replication::OpeningId;

use super::*;

const SMALLER: [u8; 8] = [0, 0, 0, 0, 0, 0, 0, 1];
const LARGER: [u8; 8] = [1, 0, 0, 0, 0, 0, 0, 0];

fn letter() -> Dot {
    Dot {
        opening: OpeningId::from_random(0x4d),
        counter: 1,
    }
}

#[test]
fn of_two_connections_one_end_dialled_the_newer_is_kept() {
    for dialled_here in [true, false] {
        for (ours, theirs) in [(SMALLER, LARGER), (LARGER, SMALLER)] {
            assert!(new_one_kept(dialled_here, dialled_here, ours, theirs));
        }
    }
}

#[test]
fn of_two_connections_each_end_dialled_the_one_the_smaller_program_run_dialled_is_kept() {
    // This end's is the smaller: the one it dialled is kept.
    assert!(new_one_kept(false, true, SMALLER, LARGER));
    assert!(!new_one_kept(true, false, SMALLER, LARGER));
    // The other's is the smaller: the one the other dialled is kept.
    assert!(new_one_kept(true, false, LARGER, SMALLER));
    assert!(!new_one_kept(false, true, LARGER, SMALLER));
}

#[tokio::test]
async fn a_connection_that_loses_is_refused_and_one_that_wins_tells_the_one_it_replaces() {
    let kept = KeptConnections::new();
    let mut first = kept.keep(letter(), SMALLER, LARGER, true).unwrap();
    assert!(kept.keep(letter(), SMALLER, LARGER, false).is_none());
    let second = kept.keep(letter(), SMALLER, LARGER, true).unwrap();
    assert!(!first.replaces_one() && second.replaces_one());
    first.replaced().await;
    assert_eq!(
        *kept.counts().borrow(),
        KeptCounts {
            met: 3,
            kept: 1,
            ended: 0
        }
    );
    drop(first);
    assert_eq!(kept.counts().borrow().kept, 1, "the one kept in its place stays");
    let one_ended = kept.one_ended();
    tokio::pin!(one_ended);
    assert!(
        tokio::time::timeout(std::time::Duration::ZERO, &mut one_ended)
            .await
            .is_err(),
        "a dialler waits while the kept connection lives"
    );
    drop(second);
    assert_eq!(
        *kept.counts().borrow(),
        KeptCounts {
            met: 3,
            kept: 0,
            ended: 2
        }
    );
    one_ended.await;
}

#[tokio::test]
async fn connections_of_other_documents_or_other_program_runs_are_kept_side_by_side() {
    let kept = KeptConnections::new();
    let memo = Dot {
        opening: OpeningId::from_random(0x4e),
        counter: 1,
    };
    let mut first = kept.keep(letter(), SMALLER, LARGER, true).unwrap();
    let _other_document = kept.keep(memo, SMALLER, LARGER, true).unwrap();
    let _other_run = kept.keep(letter(), SMALLER, [2; 8], true).unwrap();
    assert_eq!(kept.counts().borrow().kept, 3);
    assert!(
        tokio::time::timeout(std::time::Duration::ZERO, first.replaced())
            .await
            .is_err()
    );
}
