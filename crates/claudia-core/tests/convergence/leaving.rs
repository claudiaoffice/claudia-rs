//! Somebody who is cut off in the convergence harness (D3197): who makes the steps, the records that say from where on the
//! leaver no longer counts and that they may write again, and what each peer judges by, knowing some of them.

use std::collections::{BTreeMap, BTreeSet};

use claudia_core::replication::{
    AuthorId, CountedPart, CutOff, Dot, LockEntry, OpeningId, Primitives, Replica, Rights, Step, WithCutOffs,
};
use claudia_core::storage::Store;
use proptest::prelude::*;

/// The author of most steps.
pub(crate) const WRITER: AuthorId = AuthorId(7);
/// An author who may only read: every replica refuses the steps it makes, also where they are made (D3042).
const READER: AuthorId = AuthorId(8);
/// An author who may write until somebody cuts them off, and again once somebody lets them.
const LEAVER: AuthorId = AuthorId(9);

/// Who makes a step: mostly the writer.
pub(crate) fn maker() -> impl Strategy<Value = AuthorId> {
    prop_oneof![13 => Just(WRITER), 3 => Just(READER), 4 => Just(LEAVER)]
}

/// Who claims a part.
pub(crate) fn claimant() -> impl Strategy<Value = AuthorId> {
    prop_oneof![2 => Just(WRITER), 1 => Just(LEAVER)]
}

/// What somebody decided about the leaver, named by its number.
#[derive(Debug, Clone)]
enum Record {
    /// Only this much of each opening counts.
    CutOff(BTreeMap<OpeningId, CountedPart>),
    /// The leaver may write again, whatever these cut-offs said.
    Back(BTreeSet<usize>),
}

/// Every record of a run, and those each opening knew of when it began.
#[derive(Debug, Clone, Default)]
pub(crate) struct Records {
    records: Vec<Record>,
    openings: BTreeMap<OpeningId, BTreeSet<usize>>,
}

impl Records {
    /// `opening` begins, knowing of `known`.
    pub(crate) fn begins(&mut self, opening: OpeningId, known: &BTreeSet<usize>) {
        self.openings.insert(opening, known.clone());
    }

    /// Cuts the leaver off after all that `replica` has. Returns the record's number.
    pub(crate) fn cut_off<S: Store>(&mut self, replica: &Replica<S>) -> usize {
        let has = replica.acknowledged();
        let last = self.openings.keys().map(|&opening| {
            let (last_step, last_lock) = (has.steps.last(opening), has.locks.last(opening));
            (
                opening,
                CountedPart {
                    last_step,
                    locks_after: 0,
                    last_lock,
                },
            )
        });
        // An opening it has nothing of is not named.
        let last = last.filter(|(_, last)| *last != CountedPart::default()).collect();
        self.records.push(Record::CutOff(last));
        self.records.len() - 1
    }

    /// Lets the leaver write again, by somebody who knows of `known`. Returns the record's number.
    pub(crate) fn let_back(&mut self, known: &BTreeSet<usize>) -> usize {
        self.records.push(Record::Back(known.clone()));
        self.records.len() - 1
    }

    pub(crate) fn all(&self) -> BTreeSet<usize> {
        (0..self.records.len()).collect()
    }

    /// What a peer that knows of `known` judges by.
    pub(crate) fn judge(&self, known: &BTreeSet<usize>) -> Judge {
        let cut_off = |&number: &usize| match &self.records[number] {
            Record::CutOff(last) => Some(CutOff {
                author: LEAVER,
                counted: last.clone(),
                begun_after_return: self
                    .openings
                    .keys()
                    .copied()
                    .filter(|&at| self.is_since(at, number))
                    .collect(),
            }),
            Record::Back(_) => None,
        };
        WithCutOffs::new(known.iter().filter_map(cut_off).collect(), Members)
    }

    /// Whether `opening` was begun once the leaver was let back after the cut-off `number`.
    fn is_since(&self, opening: OpeningId, number: usize) -> bool {
        let lets_back = |&known: &usize| matches!(&self.records[known], Record::Back(after) if after.contains(&number));
        self.openings[&opening].iter().any(lets_back)
    }

    /// Whether the step `id` of `author` counts once every record is known, told without [`WithCutOffs`].
    pub(crate) fn counts(&self, id: Dot, author: AuthorId) -> bool {
        let lets = |(number, record): (usize, &Record)| match record {
            Record::CutOff(last) => {
                let named = last.get(&id.opening).map_or(0, |last| last.last_step);
                self.is_since(id.opening, number) || id.counter <= named
            }
            Record::Back(_) => true,
        };
        author == WRITER || (author == LEAVER && self.records.iter().enumerate().all(lets))
    }
}

/// The rights check of the harness: it refuses every step of [`READER`], and what the leaver made after a cut-off.
pub(crate) type Judge = WithCutOffs<Members>;

/// Who may write but for cut-offs: everybody but [`READER`].
#[derive(Debug, Clone)]
pub(crate) struct Members;

impl Rights<Primitives> for Members {
    fn allows(&self, step: &Step<Primitives>) -> bool {
        step.author != READER
    }

    fn allows_lock(&self, _entry: &LockEntry) -> bool {
        true
    }
}
