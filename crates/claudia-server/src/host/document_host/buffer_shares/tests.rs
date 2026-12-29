use claudia_core::replication::OpeningId;

use super::*;

fn dot(counter: u64) -> Dot {
    Dot {
        opening: OpeningId::from_random(5),
        counter,
    }
}

fn step(counter: u64) -> Waiting {
    Waiting::Step(dot(counter))
}

const ONE: EntryHash = [1; 32];

/// The only one that waits under `id`.
fn one(id: Waiting) -> (Waiting, EntryHash) {
    (id, ONE)
}

const ANA: ConnectionKey = ConnectionKey(1);
const BEN: ConnectionKey = ConnectionKey(2);
const CEM: ConnectionKey = ConnectionKey(3);

#[test]
fn a_buffer_share_is_full_at_1000_steps() {
    let mut shares = BufferShares::default();
    for counter in 1..u64::try_from(BUFFER_SHARE_STEPS).unwrap() {
        assert!(!shares.brought(ANA, one(step(counter)), 1, 0));
    }
    assert!(
        !shares.brought(BEN, one(step(5000)), 1, 0),
        "another connection's share is its own"
    );
    assert!(shares.brought(ANA, one(step(1000)), 1, 0));
    assert_eq!(shares.share_of(ANA), (BUFFER_SHARE_STEPS, BUFFER_SHARE_STEPS));
}

#[test]
fn a_buffer_share_is_full_at_16_mib() {
    let mut shares = BufferShares::default();
    assert!(!shares.brought(ANA, one(step(1)), BUFFER_SHARE_BYTES - 10, 0));
    assert!(!shares.brought(ANA, one(step(2)), 9, 0));
    assert!(shares.brought(ANA, one(step(3)), 1, 0));
}

#[test]
fn a_step_delivered_counts_no_more_and_an_emptied_share_is_forgotten() {
    let mut shares = BufferShares::default();
    shares.brought(ANA, one(step(1)), 10, 0);
    shares.brought(ANA, one(step(2)), 20, 0);
    shares.kept([step(1), step(9)]);
    assert_eq!(shares.share_of(ANA), (1, 20));
    assert_eq!(shares.bringers(step(1)), []);
    assert_eq!(shares.bringers(step(2)), [ANA]);
    shares.kept([step(2)]);
    assert!(shares.shares.is_empty());
}

#[test]
fn taking_a_share_takes_only_its_own_steps_and_names_those_that_brought_one_again() {
    let mut shares = BufferShares::default();
    shares.brought(ANA, one(step(1)), 10, 0);
    shares.brought(ANA, one(step(2)), 10, 0);
    shares.brought(BEN, one(step(3)), 10, 0);
    shares.brought_again(BEN, one(step(1)));
    shares.brought_again(ANA, one(step(1)));
    shares.brought_again(CEM, one(step(9)));
    shares.brought_again(CEM, one(step(3)));

    let taken = shares.take(ANA);

    assert_eq!(taken.steps, [(dot(1), ONE), (dot(2), ONE)]);
    assert_eq!(
        taken.ask_anew,
        BTreeSet::from([BEN]),
        "not itself, and not for a step it did not bring"
    );
    assert_eq!(shares.share_of(ANA), (0, 0));
    assert_eq!(shares.share_of(BEN), (1, 10));
    assert_eq!(
        shares.bringers(step(3)),
        [BEN, CEM],
        "the first, then those that brought it again"
    );
    assert_eq!(shares.take(ANA), TakenShare::default());
}

#[test]
fn a_connection_is_asked_anew_once_what_it_brought_waited_and_again_while_it_waits() {
    let mut shares = BufferShares::default();
    assert_eq!(shares.deadline(), None, "nothing waits, nothing is due");
    shares.brought(ANA, one(step(1)), 10, 100);
    shares.brought(ANA, one(step(2)), 10, 101);
    shares.brought(BEN, one(step(3)), 10, 101);
    assert_eq!(
        shares.deadline(),
        Some(103),
        "from the first of a share to wait, 2 s at least within whole seconds"
    );

    assert_eq!(
        shares.ask_anew_due(102),
        BTreeSet::new(),
        "not before it waited that long"
    );
    assert_eq!(shares.ask_anew_due(103), BTreeSet::from([ANA]));
    assert_eq!(shares.ask_anew_due(104), BTreeSet::from([BEN]));
    assert_eq!(shares.ask_anew_due(104), BTreeSet::new(), "once per wait");
    assert_eq!(
        shares.ask_anew_due(106),
        BTreeSet::from([ANA]),
        "again while it still waits"
    );

    shares.kept([step(1), step(2), step(3)]);
    shares.brought(ANA, one(step(4)), 10, 110);
    assert_eq!(
        shares.ask_anew_due(112),
        BTreeSet::new(),
        "a share that emptied waits afresh"
    );
}

#[test]
fn those_that_brought_one_of_a_share_again_are_asked_with_it() {
    let mut shares = BufferShares::default();
    shares.brought(ANA, one(step(1)), 10, 100);
    shares.brought(BEN, one(step(2)), 10, 102);
    shares.brought_again(CEM, one(step(1)));
    shares.brought_again(ANA, one(step(2)));
    assert_eq!(shares.ask_anew_due(103), BTreeSet::from([ANA, CEM]));
}

#[test]
fn a_clock_set_back_holds_no_ask_anew_up_for_longer_and_asks_none_sooner() {
    let mut shares = BufferShares::default();
    shares.brought(ANA, one(step(1)), 10, 1000);
    assert_eq!(shares.ask_anew_due(10), BTreeSet::new());
    assert_eq!(shares.deadline(), Some(13));
    assert_eq!(shares.ask_anew_due(13), BTreeSet::from([ANA]));
}

/// The wait of Taiga #1201, as the tests above count from it.
#[test]
fn a_connection_is_asked_anew_after_2_seconds() {
    assert_eq!(ASK_ANEW_AFTER, 2);
}

/// D3163's numbers, as the tests above count from the constants.
#[test]
fn a_buffer_share_holds_1000_steps_or_16_mib() {
    assert_eq!(BUFFER_SHARE_STEPS, 1000);
    assert_eq!(BUFFER_SHARE_BYTES, 16_777_216);
}

/// Each is up to 4 MiB: a device that sends many under one id must not fill the memory with them (D3274).
#[test]
fn each_of_several_under_one_id_counts() {
    let mut shares = BufferShares::default();
    let other = (step(1), [2; 32]);
    assert!(!shares.brought(ANA, one(step(1)), BUFFER_SHARE_BYTES - 10, 0));
    assert!(shares.brought(ANA, other, 10, 0), "together they fill the share");
    shares.brought_again(BEN, other);
    assert_eq!(shares.bringers(step(1)), [ANA, ANA, BEN]);
    assert_eq!(shares.share_of(ANA), (2, BUFFER_SHARE_BYTES));
    shares.kept([step(1)]);
    assert_eq!(shares.share_of(ANA), (0, 0), "one is kept, and the other can never be");
}
