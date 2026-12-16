//! Property tests of causal delivery: steps made on several devices that meet at random, then delivered to every
//! replica in random orders with duplicates, end in the same version vector, heads and applied steps everywhere.

mod common;

use std::collections::BTreeSet;

use claudia_core::replication::{AllowAll, DeviceId, Dot, History, Rights, Step};
use common::{ANA, AUTHOR, BEN, CEM, RefuseSpan, Toy, toy, typed};
use proptest::prelude::*;

const DEVICES: [DeviceId; 3] = [ANA, BEN, CEM];

/// One thing that happens while three devices work on one document.
#[derive(Debug, Clone)]
enum Event {
    /// The device makes a step that uses `span` dots.
    Make { device: usize, span: u32 },
    /// The device `to` receives what `from` has, in the order of a permutation drawn from `seed`.
    Meet { from: usize, to: usize, seed: u64 },
}

fn event() -> impl Strategy<Value = Event> {
    prop_oneof![
        3 => (0..3_usize, 1..4_u32).prop_map(|(device, span)| Event::Make { device, span }),
        1 => (0..3_usize, 0..3_usize, any::<u64>()).prop_map(|(from, to, seed)| Event::Meet { from, to, seed }),
    ]
}

/// A small seeded generator (xorshift), so that a permutation drawn from a seed is the same on every run.
struct Shuffler(u64);

impl Shuffler {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        let drawn = self.0 % u64::try_from(bound).unwrap_or(u64::MAX);
        usize::try_from(drawn).unwrap_or_default()
    }

    /// `steps` in a random order, with about one in three of them twice.
    fn deal(&mut self, steps: &[Step<Toy>]) -> Vec<Step<Toy>> {
        let mut dealt: Vec<Step<Toy>> = steps.to_vec();
        dealt.extend(steps.iter().filter(|_| self.below(3) == 0).cloned());
        for index in (1..dealt.len()).rev() {
            dealt.swap(index, self.below(index + 1));
        }
        dealt
    }
}

/// The histories of the three devices after `events`, every step received under `rights`.
fn work(events: &[Event], rights: &impl Rights<Toy>) -> [History<Toy>; 3] {
    let mut histories = DEVICES.map(History::new);
    for event in events {
        match *event {
            Event::Make { device, span } => {
                histories[device].make(AUTHOR, 0, toy(span), rights);
            }
            Event::Meet { from, to, seed } => {
                let dealt = Shuffler(seed | 1).deal(histories[from].steps());
                for step in dealt {
                    histories[to].receive(step, rights);
                }
            }
        }
    }
    histories
}

/// Every step any device made, delivered to `history` in an order drawn from `seed`.
fn deliver_all(history: &mut History<Toy>, made: &[Step<Toy>], seed: u64, rights: &impl Rights<Toy>) {
    for step in Shuffler(seed | 1).deal(made) {
        history.receive(step, rights);
    }
}

fn made_by_anyone(histories: &[History<Toy>]) -> Vec<Step<Toy>> {
    let mut made: Vec<Step<Toy>> = Vec::new();
    for (device, history) in DEVICES.iter().zip(histories) {
        made.extend(history.steps().iter().filter(|step| step.id.device == *device).cloned());
    }
    made
}

fn applied(history: &History<Toy>) -> BTreeSet<Dot> {
    history.applied().map(|step| step.id).collect()
}

/// The three working devices and two newcomers, each given every step in an order of its own.
fn everyone_after_delivery(events: &[Event], seeds: [u64; 5], rights: &impl Rights<Toy>) -> Vec<History<Toy>> {
    let mut replicas: Vec<History<Toy>> = work(events, rights).into();
    replicas.push(History::new(DeviceId::from_random(0xd0)));
    replicas.push(History::new(DeviceId::from_random(0xe0)));
    let made = made_by_anyone(&replicas[..3]);
    for (replica, seed) in replicas.iter_mut().zip(seeds) {
        deliver_all(replica, &made, seed, rights);
    }
    replicas
}

proptest! {
    #[test]
    fn delivery_in_any_order_with_duplicates_ends_the_same_everywhere(
        events in prop::collection::vec(event(), 0..40),
        seeds in any::<[u64; 5]>(),
    ) {
        let replicas = everyone_after_delivery(&events, seeds, &AllowAll);
        let made = made_by_anyone(&replicas[..3]);
        for replica in &replicas {
            prop_assert_eq!(replica.buffered(), 0);
            prop_assert_eq!(replica.steps().len(), made.len());
            prop_assert_eq!(replica.version_vector(), replicas[0].version_vector());
            prop_assert_eq!(replica.heads(), replicas[0].heads());
            prop_assert_eq!(applied(replica), made.iter().map(|step| step.id).collect::<BTreeSet<_>>());
        }
    }

    #[test]
    fn refused_steps_are_the_same_on_every_replica(
        events in prop::collection::vec(event(), 0..40),
        seeds in any::<[u64; 5]>(),
    ) {
        let replicas = everyone_after_delivery(&events, seeds, &RefuseSpan(2));
        let made = made_by_anyone(&replicas[..3]);
        let allowed: BTreeSet<Dot> = made.iter().filter(|step| step.payload != toy(2)).map(|step| step.id).collect();
        for replica in &replicas {
            prop_assert_eq!(replica.buffered(), 0);
            prop_assert_eq!(replica.steps().len(), made.len());
            prop_assert_eq!(replica.version_vector(), replicas[0].version_vector());
            prop_assert_eq!(replica.heads(), replicas[0].heads());
            prop_assert_eq!(applied(replica), allowed.clone());
        }
    }

    #[test]
    fn a_step_is_stamped_after_each_of_its_parents(events in prop::collection::vec(event(), 0..40)) {
        let histories = work(&events, &AllowAll);
        for history in &histories {
            for step in history.steps() {
                for parent in &step.parents {
                    let before = history.steps().iter().find(|earlier| earlier.last() == *parent).unwrap();
                    prop_assert!(before.stamp() < step.stamp());
                }
            }
        }
    }

    #[test]
    fn the_heads_are_the_steps_no_other_step_follows(events in prop::collection::vec(event(), 0..40)) {
        for history in &work(&events, &AllowAll) {
            let named: BTreeSet<Dot> = history.steps().iter().flat_map(|step| step.parents.clone()).collect();
            let heads: BTreeSet<Dot> =
                history.steps().iter().map(Step::last).filter(|last| !named.contains(last)).collect();
            prop_assert_eq!(history.heads(), &heads);
        }
    }

    #[test]
    fn a_history_replays_to_itself(events in prop::collection::vec(event(), 0..40)) {
        for (device, history) in DEVICES.iter().zip(work(&events, &RefuseSpan(2))) {
            let replayed = History::replay(*device, history.steps().to_vec(), &RefuseSpan(2)).unwrap();
            prop_assert_eq!(replayed.steps(), history.steps());
            prop_assert_eq!(replayed.version_vector(), history.version_vector());
            prop_assert_eq!(replayed.heads(), history.heads());
            prop_assert_eq!(applied(&replayed), applied(&history));
        }
    }
}

#[test]
fn a_device_that_typed_alone_needs_nothing_from_others() {
    let ana = typed(ANA, &[1, 2, 3]);
    let mut ben = History::new(BEN);
    deliver_all(&mut ben, ana.steps(), 7, &AllowAll);
    assert_eq!(ben.version_vector(), ana.version_vector());
}
