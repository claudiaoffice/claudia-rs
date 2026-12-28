//! Cut-offs (D3197, D3268): from where on nothing of an author counts any more, as whoever knows the people says.

use std::collections::{BTreeMap, BTreeSet};

use super::{AuthorId, LockEntry, OpeningId, Rights, Step};

/// How much of one opening counts, by counters: nothing, unless said otherwise.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CountedPart {
    /// The last step that counts; any of the step's dots names it.
    pub last_step: u64,
    /// The claims and releases up to this one never counted, as those from before their author could write (D3209).
    pub locks_after: u64,
    /// The last claim or release that counts.
    pub last_lock: u64,
}

/// What an author made that still counts, once a right was taken from them: the part named of each opening, and of an opening
/// that is not named nothing. The claims they had not released end with it. It leaves alone the openings begun after they got
/// the right back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CutOff {
    /// Whose steps and lock entries it is about.
    pub author: AuthorId,
    /// How much of each of the author's openings counts.
    pub counted: BTreeMap<OpeningId, CountedPart>,
    /// The author's openings begun knowing that they had got the right back.
    pub begun_after_return: BTreeSet<OpeningId>,
}

/// A rights check (D3038) with cut-offs: they alone decide what counts of an opening they are about, whether its author may
/// write today or not; everything else is for the rights check they are put before.
///
/// Of several cut-offs about one opening each must let a step count, so that two made at once, or one after the other, come to
/// the same in any order. When one comes or changes, the history is judged again
/// ([`Replica::judge_again`](super::Replica::judge_again)).
#[derive(Debug, Clone)]
pub struct WithCutOffs<R> {
    cut_offs: Vec<CutOff>,
    others: R,
}

impl<R> WithCutOffs<R> {
    /// The rights check `others` with `cut_offs` before it.
    #[must_use]
    pub fn new(cut_offs: Vec<CutOff>, others: R) -> Self {
        Self { cut_offs, others }
    }

    /// Whether `counts` holds for the part each cut-off about `opening` of `author` names; `None` when none is about it.
    fn decide(&self, author: AuthorId, opening: OpeningId, counts: impl Fn(CountedPart) -> bool) -> Option<bool> {
        let about = |cut_off: &&CutOff| cut_off.author == author && !cut_off.begun_after_return.contains(&opening);
        let named = |cut_off: &CutOff| cut_off.counted.get(&opening).copied().unwrap_or_default();
        let decided = self.cut_offs.iter().filter(about).map(|cut_off| counts(named(cut_off)));
        decided.reduce(|one, other| one && other)
    }
}

impl<P, R: Rights<P>> Rights<P> for WithCutOffs<R> {
    fn allows(&self, step: &Step<P>) -> bool {
        let counts = |part: CountedPart| step.id.counter <= part.last_step;
        let decided = self.decide(step.author, step.id.opening, counts);
        decided.unwrap_or_else(|| self.others.allows(step))
    }

    fn allows_lock(&self, entry: &LockEntry) -> bool {
        let counts = |part: CountedPart| part.locks_after < entry.id.counter && entry.id.counter <= part.last_lock;
        let decided = self.decide(entry.author, entry.id.opening, counts);
        decided.unwrap_or_else(|| self.others.allows_lock(entry))
    }

    fn is_cut_off(&self, entry: &LockEntry) -> bool {
        let decided = self.decide(entry.author, entry.id.opening, |_| true);
        decided.unwrap_or_else(|| self.others.is_cut_off(entry))
    }
}
