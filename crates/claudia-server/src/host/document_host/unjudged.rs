//! What stays to be judged of a meeting that brought a step before what it follows (D3266), or while the document was locked: the
//! step is kept, and delivered in a later meeting maybe, also after a restart. That one says nothing of it, as the step was here
//! when it began.

use std::cell::OnceCell;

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

    /// Forgets the meetings kept to be judged once every step is delivered, while none goes on that may bring more.
    pub(super) fn forget_meetings_judged(&mut self) {
        let all_judged = self.replica().is_some_and(|replica| replica.history().buffered() == 0);
        if self.met.unjudged.is_empty() || !all_judged || self.connections.any() {
            return;
        }
        self.meetings_kept.clear();
        let mut met = self.met.clone();
        met.unjudged.clear();
        self.keep_met_or_close(met);
    }

    /// The first haves of the meeting that brought `step`, one going on or one kept to be judged.
    pub(super) fn as_met(&self, step: Dot) -> Option<FirstHaves> {
        let going_on = self.connections.first_haves_as_met(step).cloned();
        going_on.or_else(|| self.unjudged_that_brought(step))
    }

    /// The first haves of the meeting kept to be judged that brought `step`.
    fn unjudged_that_brought(&self, step: Dot) -> Option<FirstHaves> {
        let theirs = self.met.unjudged.iter().filter(|meeting| meeting.theirs.contains(step));
        theirs
            .map(|meeting| self.first_haves_of(meeting))
            .find(|haves| haves.brought(step))
    }

    /// The first haves of `meeting`, kept to be judged, as far as judging asks for them.
    fn first_haves_of(&self, meeting: &UnjudgedMeeting) -> FirstHaves {
        let steps_of = |steps| Have {
            steps,
            ..Have::default()
        };
        FirstHaves {
            ours: steps_of(self.keeper().steps_when(meeting.kept_before)),
            theirs: steps_of(meeting.theirs.clone()),
        }
    }
}

/// How the document first met another device.
#[derive(Debug)]
pub(super) struct FirstMeeting {
    /// What was here, and there.
    pub(super) first: FirstHaves,
    /// How the document stood.
    pub(super) before: BeforeMeeting,
    /// The number of the last step made here that whoever wrote there should have seen, once it was asked for.
    pub(super) last: OnceCell<Option<usize>>,
}

/// The first meetings by which steps are judged, those going on before those kept to be judged, each worked out once for all the
/// steps judged together, as many are when a document is unlocked.
#[derive(Debug, Default)]
pub(super) struct FirstMeetings {
    going_on: Option<Vec<FirstMeeting>>,
    kept: Option<Vec<FirstMeeting>>,
}

impl FirstMeetings {
    /// The first meeting of `host` that brought `step`; `None` for a step of no first meeting.
    pub(super) fn that_brought<S: Store>(&mut self, step: Dot, host: &DocumentHost<S>) -> Option<&FirstMeeting>
    where
        S::Error: Send + Sync + 'static,
    {
        let meeting = |(first, before)| FirstMeeting {
            first,
            before,
            last: OnceCell::new(),
        };
        let that_brought = |meetings: &&FirstMeeting| meetings.first.brought(step);
        let going_on = self
            .going_on
            .get_or_insert_with(|| host.connections.first_meetings().map(meeting).collect());
        if let Some(brought) = going_on.iter().find(that_brought) {
            return Some(brought);
        }
        let firsts = || host.met.unjudged.iter().filter(|meeting| meeting.first);
        if !firsts().any(|meeting| meeting.theirs.contains(step)) {
            return None;
        }
        let kept = self.kept.get_or_insert_with(|| {
            let before = |meeting: &UnjudgedMeeting| BeforeMeeting {
                alone: meeting.alone,
                typed_unseen: meeting.typed_unseen,
            };
            firsts()
                .map(|kept| meeting((host.first_haves_of(kept), before(kept))))
                .collect()
        });
        kept.iter().find(that_brought)
    }
}
