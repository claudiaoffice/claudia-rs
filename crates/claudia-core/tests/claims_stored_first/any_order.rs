//! The paths that make lock entries, in any order, with the store failing and the device crashing at any point, also
//! while it recovers: whatever Ana's device handed out to Ben is released once an opening recovered for good.

use claudia_core::replication::Branch;
use proptest::prelude::*;

use super::device::{Device, Peer};

/// One thing Ana's device does.
#[derive(Debug, Clone)]
enum Event {
    /// Types a character `at` visible characters into main's text.
    Type { at: usize },
    /// Begins a lock session on main over `length` visible characters from `from`.
    Begin { from: usize, length: usize },
    /// Begins a lock session while apart.
    BeginApart,
    /// Goes apart, the live session moved onto the offline branch and ended.
    GoApart,
    /// Types in the live session and saves it.
    Key,
    /// Ends the live session.
    End,
    /// Hands the live session over at the longest time, onto `length` visible characters from `from`.
    SessionHandOver { from: usize, length: usize },
    /// Claims a visible character.
    Claim { at: usize },
    /// Releases the first claim that holds.
    Release,
    /// The store fails after `writes` more, keeping the write that fails if `lands`.
    Fail { writes: u32, lands: bool },
    /// The store works again.
    Work,
    /// Ben takes in what Ana's device handed out.
    Send,
    /// The device crashes; the next opening recovers, its store failing after `failing` writes if given.
    Crash { failing: Option<u32> },
}

fn event() -> impl Strategy<Value = Event> {
    prop_oneof![
        3 => (0..8_usize).prop_map(|at| Event::Type { at }),
        2 => (0..8_usize, 0..4_usize).prop_map(|(from, length)| Event::Begin { from, length }),
        1 => Just(Event::BeginApart),
        1 => Just(Event::GoApart),
        2 => Just(Event::Key),
        2 => Just(Event::End),
        1 => (0..8_usize, 0..4_usize).prop_map(|(from, length)| Event::SessionHandOver { from, length }),
        1 => (0..8_usize).prop_map(|at| Event::Claim { at }),
        1 => Just(Event::Release),
        1 => (0..4_u32, any::<bool>()).prop_map(|(writes, lands)| Event::Fail { writes, lands }),
        1 => Just(Event::Work),
        2 => Just(Event::Send),
        1 => proptest::option::of(0..4_u32).prop_map(|failing| Event::Crash { failing }),
    ]
}

/// Ana's device after `events`, and Ben's.
fn work(events: &[Event]) -> (Device, Peer) {
    let (mut ana, mut ben) = (Device::new(), Peer::new());
    for event in events {
        match *event {
            Event::Type { at } => ana.type_text(at, "x"),
            Event::Begin { from, length } => ana.begin(&Branch::Main, from..from + length),
            Event::BeginApart => ana.begin_apart(),
            Event::GoApart => ana.go_apart(),
            Event::Key => ana.key("y"),
            Event::End => ana.end(),
            Event::SessionHandOver { from, length } => {
                ana.hand_session_over(from..from + length);
            }
            Event::Claim { at } => {
                ana.claim(at..at + 1);
            }
            Event::Release => ana.release_first(),
            Event::Fail { writes, lands } => ana.fail(writes, lands),
            Event::Work => ana.store().work(),
            Event::Send => ben.take(&ana),
            Event::Crash { failing } => {
                ana.crash(failing);
            }
        }
    }
    (ana, ben)
}

proptest! {
    #[test]
    fn every_claim_handed_out_is_released_once_an_opening_recovered(
        events in proptest::collection::vec(event(), 1..40)
    ) {
        let (mut ana, mut ben) = work(&events);
        ana.crash_and_recover();
        ben.take(&ana);
        ana.assert_everything_handed_out_is_kept();
        ben.assert_every_claim_released();
        ana.assert_every_claim_released();
    }
}
