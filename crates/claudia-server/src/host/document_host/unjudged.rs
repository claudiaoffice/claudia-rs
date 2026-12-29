//! What stays to be judged of a meeting that brought a step before what it follows (D3266), or while the document was locked: the
//! step is kept, and delivered in a later meeting maybe, also after a restart. That one says nothing of it, as the step was here
//! when it began.

use std::cell::OnceCell;

use claudia_core::replication::{Dot, Replica, VersionVector};
use claudia_core::storage::Store;

use super::DocumentHost;
use super::connections::BeforeMeeting;
use crate::host::connections::{FirstHaves, Have};
use crate::program::UnjudgedMeeting;

/// The most meetings kept to be judged: a dishonest device can bring steps that are never delivered, each time it connects.
const UNJUDGED_MEETINGS: usize = 32;

/// The most openings of the other device that are kept of a meeting. One that lists more, as no honest one does with a document of
/// ours, is not kept: what it brings too early is not told of.
const UNJUDGED_OPENINGS: usize = 1024;

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Keeps the meeting that brings `step`, about to be kept and not to be delivered yet, as always while the document is
    /// locked: before the step, so that a crash
    /// loses nothing. A step of no meeting is passed over.
    pub(super) fn keep_the_meeting_of(&mut self, step: Dot) {
        let keeper = self.keeper();
        if keeper.steps().contains(step) || keeper.is_waiting(step) {
            return;
        }
        let Some((connection, first, before)) = self.connections.meeting_that_brings(step) else {
            return;
        };
        if self.meetings_kept.contains(&(connection, before.is_some())) {
            return;
        }
        // What judging asks for: what it brought, and what it had of the steps made here.
        let ours = &first.ours.steps;
        let asked_for = |last: &Dot| last.counter > ours.last(last.opening) || self.folder.made_here(last.opening);
        let theirs: Vec<Dot> = first.theirs.steps.lasts().filter(asked_for).collect();
        if theirs.len() > UNJUDGED_OPENINGS {
            tracing::warn!("a meeting with a device that lists too many openings is not kept to be judged");
            self.meetings_kept.insert((connection, before.is_some()));
            return;
        }
        let keeper = self.keeper();
        let meeting = UnjudgedMeeting {
            kept_before: keeper.number_kept_at(&first.ours.steps),
            kept_since: keeper.number_kept(),
            theirs: theirs.into_iter().filter(|last| last.counter > 0).collect(),
            first: before.is_some(),
            alone: before.is_some_and(|before| before.alone),
            typed_unseen: before.is_some_and(|before| before.typed_unseen),
        };
        self.meetings_kept.insert((connection, meeting.first));
        if self.met.unjudged.contains(&meeting) {
            return;
        }
        let mut met = self.met.clone();
        if met.unjudged.len() >= UNJUDGED_MEETINGS {
            // While a document stays locked every meeting is kept, and only a first one says who wrote in a copy (D3226).
            let oldest = met.unjudged.iter().position(|meeting| !meeting.first);
            met.unjudged.remove(oldest.unwrap_or(0));
        }
        met.unjudged.push(meeting);
        self.keep_met_or_close(met);
    }

    /// Forgets the meetings kept to be judged once every step is delivered, so also judged. One that goes on is kept again if it brings
    /// more that waits.
    pub(super) fn forget_meetings_judged(&mut self) {
        let some_wait = |replica: &Replica<S>| replica.history().buffered() > 0;
        if self.replica().is_none_or(some_wait) {
            return;
        }
        self.meetings_kept.clear();
        if !self.met.unjudged.is_empty() {
            let mut met = self.met.clone();
            met.unjudged.clear();
            self.keep_met_or_close(met);
        }
    }

    /// `meeting`, kept to be judged, as far as judging asks for it.
    fn judged_later(&self, meeting: &UnjudgedMeeting) -> Meeting {
        let steps_of = |steps| Have {
            steps,
            ..Have::default()
        };
        Meeting {
            first: FirstHaves {
                ours: steps_of(self.keeper().steps_when(meeting.kept_before)),
                theirs: steps_of(meeting.theirs.clone()),
            },
            before: BeforeMeeting {
                alone: meeting.alone,
                typed_unseen: meeting.typed_unseen,
            },
            judged: self.keeper().steps_when(meeting.kept_since),
            last: OnceCell::new(),
        }
    }
}

/// How the document met another device.
#[derive(Debug)]
pub(super) struct Meeting {
    /// What was here, and there, as it began.
    pub(super) first: FirstHaves,
    /// How the document stood then; as nothing special for one that is not the first.
    pub(super) before: BeforeMeeting,
    /// What it brought that was judged as it came.
    judged: VersionVector,
    /// The number of the last step made here that whoever wrote there should have seen, once it was asked for.
    pub(super) last: OnceCell<Option<usize>>,
}

impl Meeting {
    /// One that goes on.
    fn going_on(first: FirstHaves, before: BeforeMeeting) -> Self {
        Self {
            first,
            before,
            judged: VersionVector::default(),
            last: OnceCell::new(),
        }
    }

    /// Whether it brought `step`, which is to be judged by it.
    fn is_to_judge(&self, step: Dot) -> bool {
        self.first.brought(step) && !self.judged.contains(step)
    }
}

/// The meetings by which steps are judged, those going on before those kept to be judged, each worked out once for all the steps
/// judged together, as many are when a document is unlocked.
#[derive(Debug)]
pub(super) struct Meetings {
    /// Whether only first meetings count (D3226), or any (D3207).
    only_first: bool,
    going_on: Vec<Meeting>,
    /// Those kept to be judged, once one of them is asked for.
    kept: Option<Vec<Meeting>>,
}

impl Meetings {
    /// Those by which `host` judges steps as they are delivered: only first ones if `only_first`.
    pub(super) fn as_steps_come<S: Store>(only_first: bool, host: &DocumentHost<S>) -> Self {
        let going_on = if only_first {
            let firsts = host.connections.first_meetings();
            firsts.map(|(first, before)| Meeting::going_on(first, before)).collect()
        } else {
            let any = host.connections.meetings_going_on();
            any.map(|first| Meeting::going_on(first.clone(), BeforeMeeting::default()))
                .collect()
        };
        Self {
            only_first,
            going_on,
            kept: None,
        }
    }

    /// The first ones, by which what came while the document was locked is judged: all of them were kept.
    pub(super) fn first_ones_while_locked() -> Self {
        Self {
            only_first: true,
            going_on: Vec::new(),
            kept: None,
        }
    }

    /// The meeting of `host` that brought `step`, by which it is to be judged; `None` for a step of none.
    pub(super) fn that_brought<S: Store>(&mut self, step: Dot, host: &DocumentHost<S>) -> Option<&Meeting>
    where
        S::Error: Send + Sync + 'static,
    {
        let is_to_judge = |meeting: &&Meeting| meeting.is_to_judge(step);
        if let Some(meeting) = self.going_on.iter().find(is_to_judge) {
            return Some(meeting);
        }
        let only_first = self.only_first;
        let kept = || host.met.unjudged.iter().filter(move |kept| kept.first || !only_first);
        if !kept().any(|meeting| meeting.theirs.contains(step)) {
            return None;
        }
        let kept = self
            .kept
            .get_or_insert_with(|| kept().map(|meeting| host.judged_later(meeting)).collect());
        kept.iter().find(is_to_judge)
    }
}
