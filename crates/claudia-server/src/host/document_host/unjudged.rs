//! What stays to be judged of a meeting that brought a step before what it follows (D3266): the step is kept, and delivered in a
//! later meeting maybe, also after a restart. That one says nothing of it, as the step was here when it began.

use claudia_core::replication::Dot;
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
    /// Keeps the meeting that brings `step`, about to be kept and not to be delivered yet: before the step, so that a crash
    /// loses nothing. A step of no meeting is passed over.
    pub(super) fn keep_the_meeting_of(&mut self, step: Dot) {
        let keeper = self.replica.keeper();
        if keeper.steps().contains(step) || keeper.is_waiting(step) {
            return;
        }
        let (first, before) = if let Some((first, before)) = self.connections.as_first_met(step) {
            (first, Some(before))
        } else if let Some(first) = self.connections.first_haves_as_met(step) {
            (first.clone(), None)
        } else {
            return;
        };
        // What judging asks for: what it brought, and what it had of the steps made here.
        let ours = &first.ours.steps;
        let asked_for = |last: &Dot| last.counter > ours.last(last.opening) || self.folder.made_here(last.opening);
        let theirs: Vec<Dot> = first.theirs.steps.lasts().filter(asked_for).collect();
        if theirs.len() > UNJUDGED_OPENINGS {
            tracing::warn!("a meeting with a device that lists too many openings is not kept to be judged");
            return;
        }
        let keeper = self.replica.keeper();
        let meeting = UnjudgedMeeting {
            kept_before: keeper.number_kept_at(&first.ours.steps),
            theirs: theirs.into_iter().filter(|last| last.counter > 0).collect(),
            first: before.is_some(),
            alone: before.is_some_and(|before| before.alone),
            typed_unseen: before.is_some_and(|before| before.typed_unseen),
        };
        if self.met.unjudged.contains(&meeting) {
            return;
        }
        let mut met = self.met.clone();
        if met.unjudged.len() >= UNJUDGED_MEETINGS {
            met.unjudged.remove(0);
        }
        met.unjudged.push(meeting);
        self.keep_met_or_close(met);
    }

    /// Forgets the meetings kept to be judged once every step is delivered, while none goes on that may bring more.
    pub(super) fn forget_meetings_judged(&mut self) {
        if self.met.unjudged.is_empty() || self.replica.history().buffered() > 0 || self.connections.any() {
            return;
        }
        let mut met = self.met.clone();
        met.unjudged.clear();
        self.keep_met_or_close(met);
    }

    /// What was here, and there, as the document first met who had `step`, and how it stood then: of a meeting going on, or of
    /// one kept to be judged.
    pub(super) fn as_first_met(&self, step: Dot) -> Option<(FirstHaves, BeforeMeeting)> {
        self.connections.as_first_met(step).or_else(|| {
            let (first, meeting) = self.unjudged_that_brought(step, true)?;
            let before = BeforeMeeting {
                alone: meeting.alone,
                typed_unseen: meeting.typed_unseen,
            };
            Some((first, before))
        })
    }

    /// The first haves of the meeting that brought `step`, one going on or one kept to be judged.
    pub(super) fn as_met(&self, step: Dot) -> Option<FirstHaves> {
        let going_on = self.connections.first_haves_as_met(step).cloned();
        going_on.or_else(|| Some(self.unjudged_that_brought(step, false)?.0))
    }

    /// The meeting kept to be judged that brought `step`, with its first haves: only a first one if `first`.
    fn unjudged_that_brought(&self, step: Dot, first: bool) -> Option<(FirstHaves, &UnjudgedMeeting)> {
        let theirs = self.met.unjudged.iter().filter(|meeting| meeting.theirs.contains(step));
        theirs.filter(|meeting| meeting.first || !first).find_map(|meeting| {
            let steps_of = |steps| Have {
                steps,
                ..Have::default()
            };
            let haves = FirstHaves {
                ours: steps_of(self.replica.keeper().steps_when(meeting.kept_before)),
                theirs: steps_of(meeting.theirs.clone()),
            };
            haves.brought(step).then_some((haves, meeting))
        })
    }
}
