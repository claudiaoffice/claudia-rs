//! The footprint index (D3030): the footprint of every delivered step, with the steps that use, remove and set each
//! thing, and what each merge brings in, so that what meets a footprint is found without a walk through the history.

use std::collections::BTreeMap;

use super::{Dot, DotRange, Footprint, History, Key, Primitives};

/// The footprints of a replica's delivered steps, by number, and the steps found by each thing and register they
/// touch. Its queries find candidates by thing and register only: whether a candidate is on a branch, refused or
/// seen is for the caller to judge.
#[derive(Debug, Clone, Default)]
pub(crate) struct FootprintIndex {
    footprints: Vec<Footprint>,
    /// The steps that use each thing: write in it or name it, and do not remove it.
    users: BTreeMap<Dot, Vec<usize>>,
    /// The steps that remove ids, by the first id of each range they remove.
    removers: BTreeMap<Dot, Vec<usize>>,
    /// The steps that set each register.
    setters: BTreeMap<Key, Vec<usize>>,
    /// The steps each merge brings in (P2P design, decision 21).
    brought: BTreeMap<usize, Vec<usize>>,
}

impl FootprintIndex {
    /// Takes in the steps of `history` delivered from number `first` on.
    pub(crate) fn take_in(&mut self, history: &History<Primitives>, first: usize) {
        self.take_in_merges(history, first);
        for (number, step) in history.steps().iter().enumerate().skip(first) {
            let footprint = Footprint::of(&step.payload);
            for thing in footprint.uses() {
                self.users.entry(thing).or_default().push(number);
            }
            for range in &footprint.removes {
                self.removers.entry(range.first_dot()).or_default().push(number);
            }
            for register in &footprint.sets {
                self.setters.entry(register.clone()).or_default().push(number);
            }
            self.footprints.push(footprint);
        }
    }

    /// Works out anew what each merge of `history` brings in: a refused one brings in nothing, and which are refused changed.
    pub(crate) fn judge_again(&mut self, history: &History<Primitives>) {
        self.brought.clear();
        self.take_in_merges(history, 0);
    }

    fn take_in_merges(&mut self, history: &History<Primitives>, first: usize) {
        let numbers = first..history.steps().len();
        let merges = numbers.filter_map(|number| {
            let brought = history.brought_in(number);
            (!brought.is_empty()).then_some((number, brought))
        });
        self.brought.extend(merges);
    }

    /// The footprint of the delivered step `number`.
    pub(crate) fn footprint(&self, number: usize) -> &Footprint {
        &self.footprints[number]
    }

    /// The steps that use a thing `footprint` removes: those it would cross (D3036).
    pub(crate) fn using_removed<'a>(&'a self, footprint: &'a Footprint) -> impl Iterator<Item = usize> + 'a {
        // An empty range (first after last) removes nothing.
        footprint
            .removes
            .iter()
            .filter(|range| range.first <= range.last)
            .flat_map(|range| self.users.range(range.first_dot()..=range.last_dot()))
            .flat_map(|(_, users)| users)
            .copied()
    }

    /// The steps that may remove a thing `footprint` uses: every step whose removed range starts at or before the
    /// thing in its opening, so every step that removes it, and some that do not.
    pub(crate) fn removing_used<'a>(&'a self, footprint: &'a Footprint) -> impl Iterator<Item = usize> + 'a {
        footprint
            .uses()
            .flat_map(|thing| {
                let start = Dot {
                    opening: thing.opening,
                    counter: 0,
                };
                self.removers.range(start..=thing)
            })
            .flat_map(|(_, removers)| removers)
            .copied()
    }

    /// The steps that set a register `footprint` sets.
    pub(crate) fn setting<'a>(&'a self, footprint: &'a Footprint) -> impl Iterator<Item = usize> + 'a {
        footprint
            .sets
            .iter()
            .filter_map(|register| self.setters.get(register))
            .flatten()
            .copied()
    }

    /// Whether the delivered step `number`, or a step it brings in as a merge, touches an id of `held` (D3030).
    pub(crate) fn touches(&self, number: usize, held: &[DotRange]) -> bool {
        self.footprints[number].meets(held)
            || self
                .brought
                .get(&number)
                .is_some_and(|brought| brought.iter().any(|&other| self.footprints[other].meets(held)))
    }
}

#[cfg(test)]
mod tests;
