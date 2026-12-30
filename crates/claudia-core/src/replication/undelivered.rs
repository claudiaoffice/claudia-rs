//! What is here and not delivered yet, as it follows what is not: steps, and lock entries (D3265). Only ids are kept, each
//! under one thing it lacks, so that a delivery looks again only at what waited for it.
//!
//! What can be delivered is delivered in the order it came, which is the order of the document's file. So a replica opened
//! from the file delivers in the order in which it was delivered live.

use std::collections::{BTreeMap, BTreeSet};

use super::{Dot, LockEntry, OpeningId, Step};
use crate::storage::Opened;

/// What something waits for: steps and lock entries are numbered apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Missing {
    /// The step that has this dot.
    Step(Dot),
    /// The lock entry of this id.
    Lock(Dot),
    /// That it is known who opened this.
    Opening(OpeningId),
}

/// Whether something can be delivered now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Readiness {
    /// It can.
    Ready,
    /// It follows this, which is not delivered.
    Lacks(Missing),
    /// It never can, such as the creating step of another document, or what follows more than the limit (D3163).
    Never,
}

/// Where the content of what waits is read from, by its id.
pub(crate) trait Source<T> {
    /// Why it could not be read.
    type Error;

    /// What has the id `id`, as far as it can be read.
    fn take(&mut self, id: Dot) -> Result<Opened<T>, Self::Error>;

    /// `item`, taken before, still waits.
    fn put_back(&mut self, _item: T) {}
}

/// What waits is held in memory.
impl<P> Source<Step<P>> for BTreeMap<Dot, Step<P>> {
    type Error = std::convert::Infallible;

    fn take(&mut self, id: Dot) -> Result<Opened<Step<P>>, Self::Error> {
        Ok(self.remove(&id).map_or(Opened::Never, Opened::Read))
    }

    fn put_back(&mut self, step: Step<P>) {
        self.insert(step.id, step);
    }
}

/// What was read from a store at once.
impl<T: HasId> Source<T> for BTreeMap<Dot, Opened<T>> {
    type Error = std::convert::Infallible;

    fn take(&mut self, id: Dot) -> Result<Opened<T>, Self::Error> {
        Ok(self.remove(&id).unwrap_or(Opened::Never))
    }

    fn put_back(&mut self, item: T) {
        self.insert(item.id(), Opened::Read(item));
    }
}

/// A step or lock entry.
pub(crate) trait HasId {
    fn id(&self) -> Dot;
}

impl<P> HasId for Step<P> {
    fn id(&self) -> Dot {
        self.id
    }
}

impl HasId for LockEntry {
    fn id(&self) -> Dot {
        self.id
    }
}

/// The ids of what is here and not delivered, in the order it came.
#[derive(Debug, Clone, Default)]
pub(crate) struct Undelivered {
    /// The place in the order that the next one gets.
    next: u64,
    /// Each one's place in the order.
    places: BTreeMap<Dot, u64>,
    /// Those that wait, under one thing each lacks.
    lacking: BTreeMap<Missing, Vec<Dot>>,
    /// Those to look at: new here, or what they lacked was delivered.
    to_look_at: BTreeSet<(u64, Dot)>,
}

impl Undelivered {
    /// Takes in `id`, which came after those before it.
    pub(crate) fn came(&mut self, id: Dot) {
        if self.places.contains_key(&id) {
            return;
        }
        self.places.insert(id, self.next);
        self.to_look_at.insert((self.next, id));
        self.next += 1;
    }

    /// The first of those to look at, in the order they came.
    pub(crate) fn first(&self) -> Option<Dot> {
        self.to_look_at.first().map(|&(_, id)| id)
    }

    /// `id`, looked at, is `ready`, or not.
    pub(crate) fn looked_at(&mut self, id: Dot, ready: Readiness) {
        let Some(&place) = self.places.get(&id) else {
            return;
        };
        self.to_look_at.remove(&(place, id));
        match ready {
            Readiness::Ready => {
                self.places.remove(&id);
            }
            Readiness::Lacks(missing) => self.lacking.entry(missing).or_default().push(id),
            Readiness::Never => {}
        }
    }

    /// What is from `first` to `last` was delivered: those that lacked something of it are to be looked at again.
    pub(crate) fn delivered(&mut self, first: Missing, last: Missing) {
        while let Some((&missing, _)) = self.lacking.range(first..=last).next() {
            for id in self.lacking.remove(&missing).unwrap_or_default() {
                if let Some(&place) = self.places.get(&id) {
                    self.to_look_at.insert((place, id));
                }
            }
        }
    }

    /// It is known now who opened `openings`: what waits for that is to be looked at again.
    pub(crate) fn openings_judged(&mut self, openings: &[OpeningId]) {
        for &opening in openings {
            self.delivered(Missing::Opening(opening), Missing::Opening(opening));
        }
    }

    /// Nothing of `openings` is here any more.
    pub(crate) fn dropped(&mut self, openings: &BTreeSet<OpeningId>) {
        let stays = |id: &Dot| !openings.contains(&id.opening);
        self.places.retain(|id, _| stays(id));
        self.to_look_at.retain(|(_, id)| stays(id));
        self.lacking.retain(|_, waiting| {
            waiting.retain(stays);
            !waiting.is_empty()
        });
    }

    /// How many lack a step or lock entry that is not here: not those that wait to be known by whom they are, nor those that never can be
    /// delivered, as asking for what they lack brings nothing.
    pub(crate) fn lacking(&self) -> usize {
        let of_entries = self.lacking.iter();
        let of_entries = of_entries.filter(|(missing, _)| !matches!(missing, Missing::Opening(_)));
        of_entries.map(|(_, waiting)| waiting.len()).sum()
    }

    /// Whether `id` is here and not delivered.
    pub(crate) fn has(&self, id: Dot) -> bool {
        self.places.contains_key(&id)
    }

    /// The ids of what is.
    pub(crate) fn ids(&self) -> impl Iterator<Item = Dot> + '_ {
        self.places.keys().copied()
    }

    /// How many are.
    pub(crate) fn len(&self) -> usize {
        self.places.len()
    }
}
