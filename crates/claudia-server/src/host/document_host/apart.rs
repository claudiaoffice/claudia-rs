//! Offline and back (Taiga #1063): when the device counts itself apart for the document (the design skeleton's Q1: no
//! connection caught up for 1 s, once the document met another device here), going apart in D3120's order, and the
//! meeting decision when a connection catches up again (Q3): both wrote when a step of another device came since this one
//! went apart, and this one wrote too (D3207). Then each device stays on its branch, unmerged (#1099); otherwise each merges
//! its own offline branch into main. Where the author works is kept in the document's folder (`place-<user>.toml`, Q5).

use std::collections::BTreeSet;

use claudia_core::replication::{AllowAll, AuthorId, Branch, Dot, MakeError, Primitives, Step, VersionVector};
use claudia_core::storage::Store;

use super::document::Document;
use super::signing_in::SignedIn;
use super::unjudged::Meetings;
use super::written::{is_writing, lacks_what_was_written};
use super::{DocumentHost, HostNow, HostOutput, MadeHere, ShownTextChange};
use crate::host::connections::{ConnectionKey, FirstHaves};
use crate::host::{KnownBranches, OtherWrote, WindowEvent};
use crate::program::{ApartBranch, AuthorPlace, OtherBranch, PlaceBranch};

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Whether the device waits to count itself apart: somebody is signed in, the document met another device here, it is not
    /// apart, and no connection of it is caught up. The document host's task tells [`DocumentHost::grace_over`] once this has
    /// held for the grace, 1 s, on its monotonic clock (Q1), so that a blip does not fork the text.
    #[must_use]
    pub fn waits_to_go_apart(&self) -> bool {
        let on_a_branch_of_all = self.place().is_some_and(|place| place.apart.is_none());
        self.met.has_met && on_a_branch_of_all && !self.connected()
    }

    /// Whether the device counts itself apart (Q1, D3129): never while the document is locked, in which nobody writes.
    #[must_use]
    pub fn is_apart(&self) -> bool {
        self.place().is_some_and(|place| place.apart.is_some())
    }

    /// The grace is over at `now`: if the device still waits to go apart, it goes apart. Otherwise nothing happens.
    pub fn grace_over(&mut self, now: HostNow) -> HostOutput {
        if !self.waits_to_go_apart() {
            return HostOutput::default();
        }
        self.device_apart(now)
    }

    /// The device has gone apart (D3120), in the order that survives a kill: it stores that it is apart, with the
    /// heads its offline branch starts from (step 1); then its live session moves onto the offline branch and ends
    /// there, and later sessions claim nothing (steps 2 and 3); its windows are told (step 4). On a kept branch it
    /// stays on that branch (Q5). Apart already, it does nothing. When the place cannot be stored, the document
    /// closes, as when its store fails (D3093): a device that went apart without it would forget its branch at a kill.
    pub fn device_apart(&mut self, now: HostNow) -> HostOutput {
        let mut output = HostOutput::default();
        let (Some(mut place), Some(after)) = (self.place().cloned(), self.last_delivered()) else {
            return output;
        };
        if place.apart.is_some() {
            return output;
        }
        place.apart = Some(match place.branch {
            PlaceBranch::Kept { .. } => ApartBranch::OnKept,
            PlaceBranch::Main | PlaceBranch::Merging { .. } => ApartBranch::FromMain {
                from: self.offline_start(),
                after,
                started: None,
                also_wrote: None,
            },
        });
        if !self.keep_place(place) {
            return self.finish(output, now, ShownTextChange::Any { cause: None });
        }
        let offline = self.offline_branch();
        if let Some((sessions, mut parts)) = self.parts() {
            output = sessions.go_apart(&mut parts, offline, now);
        }
        self.tell_connected(&mut output);
        self.finish(output, now, ShownTextChange::Any { cause: None })
    }

    /// What an offline branch not started yet starts from: main's heads as they are now, with the author's own steps
    /// pending there. The branch waiting to be merged is in the new one too, so that its words stay shown and the merge
    /// at the next meeting brings both in.
    fn offline_start(&mut self) -> BTreeSet<Dot> {
        let Some(SignedIn {
            sessions,
            replica,
            place,
            ..
        }) = self.signed_in_mut()
        else {
            return BTreeSet::new();
        };
        let mut from = sessions.offline_heads(replica);
        if let PlaceBranch::Merging { offline } = place.branch {
            from.extend(replica.branch(&Branch::Id(offline)).heads().iter().copied());
        }
        from
    }

    /// The step delivered last.
    fn last_delivered(&self) -> Option<Dot> {
        self.replica()?.history().steps().last().map(|step| step.id)
    }

    /// A connection caught up at `now`: the document has met another device (Q1), and the device is connected
    /// (D3164). The first one after the device was apart decides (Q3). While the document is locked, what is to be done about
    /// it is only kept, until somebody signs in (D3188).
    pub(super) fn met(&mut self, connection: ConnectionKey, was_connected: bool, now: HostNow) -> HostOutput {
        let mut output = HostOutput::default();
        let mut met = self.met.clone();
        met.has_met = true;
        if met.came_as_a_file && self.first_haves(connection).is_some() {
            self.let_go_what_came_with_the_file(&mut met);
            met.came_as_a_file = false;
        }
        if self.is_alone() {
            met.alone = false;
            met.together_once = Some(self.keeper().number_kept());
        }
        self.work_out_what_was_met(&mut met);
        self.keep_met_or_close(met);
        if self.write_failed || self.user().is_none() {
            return output;
        }
        // Before the meeting merges: a claim that came with the file would refuse the merge, or hide it (D3228).
        self.settle_what_was_met(&mut output, now);
        let was_apart = self.is_apart();
        if was_apart {
            if let Some(first) = self.connections.judging(connection) {
                let before = first.ours.steps.clone();
                self.meet(&[first], &before, now, &mut output);
            } else {
                // A connection sends its have before its catch-up, so a caught up comes after it: not from an honest peer.
                tracing::warn!("a connection caught up without a first have; the device stays apart");
            }
        }
        self.connections.meetings_decided();
        if !was_connected || was_apart != self.is_apart() {
            self.tell_connected(&mut output);
        }
        output
    }

    /// Ends the live session before a connection takes this end's first have, by which a meeting is decided: while the device is
    /// apart, or was the last that had the document (D3218). The words of a session not yet ended are in no step, so a have
    /// taken before would miss them (Taiga #1063).
    pub(super) fn end_live_before_meeting(&mut self, now: HostNow) -> HostOutput {
        let mut output = HostOutput::default();
        if (self.is_apart() || self.is_alone())
            && let Some((sessions, mut parts)) = self.parts()
            && sessions.end_live(&mut parts, &mut output, now)
        {
            return self.finish(output, now, ShownTextChange::Any { cause: None });
        }
        output
    }

    /// Decides the meeting that came while the document was locked, if a connection is still caught up, now that who signs in
    /// is where they were.
    pub(super) fn meet_who_is_connected(&mut self, now: HostNow, output: &mut HostOutput) {
        let caught_up = self.connections.caught_up();
        let met: Vec<FirstHaves> = caught_up.filter_map(|key| self.connections.judging(key)).collect();
        if !met.is_empty() {
            // With what a crash left, which was written before the meeting.
            let before = self.version_vector().clone();
            self.meet(&met, &before, now, output);
            self.connections.meetings_decided();
        }
    }

    /// The meeting decision (Q3), on `met`, the first haves that judge the meeting with each device met (D3182): the live session ends first
    /// (D3120); if both wrote, each stays on its branch, unmerged, and the windows are told of the other's (#1099, Q7);
    /// otherwise the offline branch, if started, is merged into main. A device apart on its kept branch decides nothing (Q5).
    ///
    /// The others wrote if a step of another device came since this one went apart, however it came: also over a connection
    /// that broke, or while the document was locked (D3207); not what they typed after this meeting. Here somebody wrote if
    /// the offline branch had started, `before` being the steps from before the meeting, or the other end lacked something
    /// written, as in the grace, now or as the place keeps it of a connection that is gone. Who only changed the page has not
    /// written ([`is_writing`]).
    fn meet(&mut self, met: &[FirstHaves], before: &VersionVector, now: HostNow, output: &mut HostOutput) {
        let ended = self
            .parts()
            .is_some_and(|(sessions, mut parts)| sessions.end_live(&mut parts, output, now));
        let Some(mut place) = self.place().cloned().filter(|_| ended) else {
            return;
        };
        if let Some(ApartBranch::FromMain { after, also_wrote, .. }) = place.apart.take() {
            let started = self.started_branch();
            let had_started = started.is_some_and(|started| before.contains(started));
            let both_wrote = met.iter().find_map(|first| {
                let wrote_here = had_started || self.was_written_unseen(first);
                self.branch_others_wrote_on_since(after, first).filter(|_| wrote_here)
            });
            if let Some(others) = both_wrote.or(also_wrote) {
                if let Some(branch) = started {
                    place.branch = PlaceBranch::Kept { branch };
                }
                if let Some(told) = self.note_other(others, false, &mut place) {
                    self.tell_windows(output, &told);
                }
            } else if let Some(offline) = started {
                place.branch = PlaceBranch::Merging { offline };
            }
        }
        self.come_back_to(place, output, now);
    }

    /// Whether the other end lacked something written here as the devices met, by their `first` haves.
    fn was_written_unseen(&self, first: &FirstHaves) -> bool {
        let (theirs, ours) = (&first.theirs.steps, &first.ours.steps);
        self.replica()
            .is_some_and(|replica| lacks_what_was_written(theirs, ours, replica.history()))
    }

    /// The branch the author types on, if it is one of their own that has a step.
    pub(super) fn started_branch(&self) -> Option<Dot> {
        match self.branch() {
            Branch::Id(started) => Some(*started),
            _ => None,
        }
    }

    /// Keeps `place`, in which the author is no longer apart, goes on on its branch, and merges the offline branch that waits,
    /// if one does.
    pub(super) fn come_back_to(&mut self, place: AuthorPlace, output: &mut HostOutput, now: HostNow) {
        if !self.keep_place(place) {
            return;
        }
        let branch = self.place_branch();
        if let Some((sessions, mut parts)) = self.parts() {
            let back = sessions.come_back(&mut parts, branch, now);
            output.extend(back);
        }
        self.merge_if_waiting(now, output);
    }

    /// Keeps in the place which branch another device wrote on without having seen what was written here on main, as in the
    /// grace, while this one is apart, as the last `delivered` steps came (D3207): the connection that brought them may go before
    /// it is caught up, and by the next one's first haves neither end lacks anything (Taiga #1248). Not main: what is written there
    /// she finds in her text, at the latest after a restart. Nor is what came while the document was locked, as decided (D3207).
    pub(super) fn keep_who_also_wrote_apart(&mut self, delivered: usize) {
        let steps = self.replica().map_or(0, |replica| replica.history().steps().len());
        let main = self.main();
        let Some(mut place) = self.place().cloned() else {
            return;
        };
        if let Some(ApartBranch::FromMain { also_wrote, .. }) = &mut place.apart {
            let meetings = Meetings::as_steps_come(false, self);
            *also_wrote = self
                .first_to_write_beside_main(*also_wrote, steps - delivered, meetings)
                .filter(|&(branch, _)| Some(branch) != main);
        }
        if self.place() != Some(&place) {
            self.keep_place(place);
        }
    }

    /// Notes in `place` the branch another device wrote on while apart, with the author of its first step that came, and
    /// returns what the windows are told of it; `None` when it is main and the author is on main too, unless both texts are
    /// `together` in it since the author had no place left that has the document (D3218).
    fn note_other(
        &self,
        (branch, author): (Dot, AuthorId),
        together: bool,
        place: &mut AuthorPlace,
    ) -> Option<WindowEvent> {
        if place.is_on_main() && Some(branch) == self.main() && !together {
            return None;
        }
        let other = OtherBranch {
            branch,
            author: Some(author),
            author_name: self.name_of(author).map(str::to_owned),
            together,
        };
        match place.others.iter_mut().find(|noted| noted.branch == branch) {
            // Noted while the author was elsewhere, as before the file was put back from a backup.
            Some(noted) if together => *noted = other.clone(),
            Some(_) => {}
            None => place.others.push(other.clone()),
        }
        Some(WindowEvent::OtherWroteApart(self.other_wrote(&other)))
    }

    /// Notes `wrote` in the place of who is signed in, as [`note_other`](Self::note_other) does, and tells the windows.
    pub(super) fn note_and_tell(&mut self, wrote: (Dot, AuthorId), together: bool, output: &mut HostOutput) {
        if let Some(mut place) = self.place().cloned()
            && let Some(told) = self.note_other(wrote, together, &mut place)
            && self.keep_place(place)
        {
            self.tell_windows(output, &told);
        }
    }

    /// Notes the branches off main that `counts_now` wrote on, who count from now on and did not as the devices met: nobody was
    /// told of them then (D3209). One merged into main meanwhile is none of them.
    pub(super) fn note_branches_of(&mut self, counts_now: &BTreeSet<AuthorId>, output: &mut HostOutput) {
        let main = self.main();
        let Some(replica) = self.replica_mut() else {
            return;
        };
        let (history, view) = replica.history_and_branch(&Branch::Main);
        let steps = history.steps().iter().enumerate();
        let apart = steps.filter(|(number, step)| {
            Some(step.branch) != main && counts_now.contains(&step.author) && !view.shows(*number)
        });
        let wrote: BTreeSet<(Dot, AuthorId)> = apart
            .filter(|(_, step)| !history.is_refused(step.id))
            .map(|(_, step)| (step.branch, step.author))
            .collect();
        for wrote in wrote {
            self.note_and_tell(wrote, false, output);
        }
    }

    /// The branch another device wrote on since the step `after` was the last here (D3207) and before the meeting whose first
    /// haves are `first`: that of the first step main does not have, with its author, or main when it has all of them, made there
    /// or merged since (Q7, D3130); `None` when none wrote.
    fn branch_others_wrote_on_since(&mut self, after: Dot, first: &FirstHaves) -> Option<(Dot, AuthorId)> {
        let came = |&step: &Dot| first.ours.steps.contains(step) || first.theirs.steps.contains(step);
        let came: BTreeSet<Dot> = self.steps_of_others_since(after).filter(came).collect();
        let wrote = self.what_others_wrote(|step| came.contains(&step));
        let main = self.main();
        wrote.off_main.or(main.zip(wrote.on_main))
    }

    /// The steps that came from other devices after `after`.
    pub(super) fn steps_of_others_since(&self, after: Dot) -> impl Iterator<Item = Dot> + '_ {
        let steps = self.replica().map_or(&[][..], |replica| replica.history().steps());
        let from = steps.iter().position(|step| step.id == after).map_or(0, |at| at + 1);
        let since = steps[from..].iter().map(|step| step.id);
        since.filter(|step| !self.folder.made_here(step.opening))
    }

    /// The first of the steps that `came` and that main does not have, and the first that it has, made there or merged since, of
    /// those in which somebody wrote.
    pub(super) fn what_others_wrote(&mut self, came: impl Fn(Dot) -> bool) -> OthersWrote {
        let mut wrote = OthersWrote::default();
        let Some(replica) = self.replica_mut() else {
            return wrote;
        };
        let (history, view) = replica.history_and_branch(&Branch::Main);
        let counted = |step: &Step<Primitives>| came(step.id) && !history.is_refused(step.id) && is_writing(step);
        for (number, step) in (history.steps().iter().enumerate()).filter(|(_, step)| counted(step)) {
            // One made on main that waits for a claim is of main all the same.
            if view.shows(number) || Some(step.branch) == history.creating_step() {
                wrote.on_main.get_or_insert(step.author);
            } else {
                wrote.off_main.get_or_insert((step.branch, step.author));
            }
        }
        wrote
    }

    /// What `branches` lists (Taiga #1063): the author's own branch, and the branches others wrote while apart, as the
    /// place keeps them, so that they survive a reload and a restart (the owner, 2026-12-20).
    #[must_use]
    pub fn branches(&self) -> KnownBranches {
        let Some(place) = self.place() else {
            return KnownBranches::default();
        };
        let own = match (&place.apart, &place.branch) {
            (Some(ApartBranch::FromMain { started, .. }), _) => *started,
            (_, PlaceBranch::Kept { branch }) => Some(*branch),
            (_, PlaceBranch::Main | PlaceBranch::Merging { .. }) => None,
        };
        KnownBranches {
            own,
            others: place.others.iter().map(|other| self.other_wrote(other)).collect(),
        }
    }

    /// `other` as its note names it: of kind main when it is main's (the owner, 2026-12-20).
    fn other_wrote(&self, other: &OtherBranch) -> OtherWrote {
        OtherWrote {
            branch: other.branch,
            author_name: other.author_name.clone(),
            on_main: self.main() == Some(other.branch),
            together: other.together,
        }
    }

    /// Merges the author's offline branch into main while the place says it waits to (D3027 as amended): one step,
    /// which waits while a claim on main touches what it brings in (D3065), and is made again after each command,
    /// so at that claim's release.
    pub(super) fn merge_if_waiting(&mut self, now: HostNow, output: &mut HostOutput) {
        let Some(mut place) = self.place().cloned() else {
            return;
        };
        let (PlaceBranch::Merging { offline }, None, Some(user)) = (&place.branch, &place.apart, self.user()) else {
            return;
        };
        let offline = *offline;
        let Document::Unlocked(signed_in) = &mut self.document else {
            return;
        };
        let merged = signed_in.replica.merge(
            user,
            now.wall_seconds,
            &Branch::Main,
            &[Branch::Id(offline)],
            Primitives::default(),
            &AllowAll,
        );
        match merged {
            Ok(step) => output.made.push(MadeHere::Step(step.clone())),
            Err(MakeError::Held { .. }) => return,
            Err(MakeError::Store(_)) => {
                tracing::warn!("the store failed while merging an offline branch; the document closes");
                self.write_failed = true;
                return;
            }
            Err(refused) => {
                // Not a merge this replica can make: the branch stays apart, kept for the person (Taiga #1066).
                tracing::warn!(%refused, "an offline branch could not be merged into main; it is kept");
                place.branch = PlaceBranch::Kept { branch: offline };
                self.keep_place(place);
                return;
            }
        }
        place.branch = PlaceBranch::Main;
        self.keep_place(place);
    }

    /// Where the author types: the offline branch while apart, else their place's branch.
    pub(super) fn offline_branch(&self) -> Branch {
        match self.place().and_then(|place| place.apart.as_ref()) {
            Some(ApartBranch::FromMain {
                started: Some(started), ..
            }) => Branch::Id(*started),
            Some(ApartBranch::FromMain { from, .. }) => Branch::From(from.clone()),
            Some(ApartBranch::OnKept) | None => self.place_branch(),
        }
    }

    /// The branch the author's work goes on when the device is not apart.
    fn place_branch(&self) -> Branch {
        match self.place().map(|place| &place.branch) {
            Some(PlaceBranch::Kept { branch }) => Branch::Id(*branch),
            _ => Branch::Main,
        }
    }

    /// Takes in `place`, where the author works as the folder keeps it, once recovery is done, so that an apart H
    /// includes the recovered result (Q1): the typing goes on that branch, claiming nothing while apart. An offline
    /// branch whose first step was made, but not stored as started before a kill, is found again by that step. One not
    /// started starts from main as it is now, as somebody may have put a newer copy of the file in place of the one that
    /// was only read (D3228).
    pub(super) fn resume_place(&mut self, mut place: AuthorPlace, now: HostNow) -> HostOutput {
        self.set_place(place.clone());
        if let Some(ApartBranch::FromMain {
            from, after, started, ..
        }) = &mut place.apart
            && started.is_none()
        {
            *started = self.started_from(from);
            if started.is_none() {
                *from = self.offline_start();
                // What came while the document was locked is on main as they find it now, unless the meeting is decided next.
                if let Some(last) = self.last_delivered().filter(|_| !self.connected()) {
                    *after = last;
                }
            }
        }
        if self.place() != Some(&place) {
            self.keep_place(place);
        }
        let branch = self.offline_branch();
        let apart = self.is_apart();
        let Some((sessions, mut parts)) = self.parts() else {
            return HostOutput::default();
        };
        if apart {
            sessions.go_apart(&mut parts, branch, now)
        } else {
            sessions.come_back(&mut parts, branch, now)
        }
    }

    /// The first step of the offline branch of who is signed in from `from`, if it was made here: a step of theirs that
    /// starts a branch of its own on exactly those heads.
    fn started_from(&self, from: &BTreeSet<Dot>) -> Option<Dot> {
        let user = self.user()?;
        self.replica()?
            .history()
            .steps()
            .iter()
            .find(|step| {
                step.author == user
                    && self.folder.made_here_by(step.id.opening, user)
                    && step.branch == step.id
                    && step.parents.iter().copied().collect::<BTreeSet<_>>() == *from
            })
            .map(|step| step.id)
    }

    /// Takes in that the typing started its offline branch: the place stores the branch's first step (D3120).
    pub(super) fn keep_started(&mut self) {
        let (Some(mut place), Branch::Id(first)) = (self.place().cloned(), self.branch().clone()) else {
            return;
        };
        if let Some(ApartBranch::FromMain { started, .. }) = &mut place.apart
            && started.is_none()
        {
            *started = Some(first);
            self.keep_place(place);
        }
    }

    /// Stores `place` and keeps it; when it cannot be stored, the document closes (D3093), said, and the place stays
    /// as it was. Returns whether it was stored.
    pub(super) fn keep_place(&mut self, place: AuthorPlace) -> bool {
        let Some(user) = self.user() else {
            return false;
        };
        if self.folder.keep_place_of(user, &place).is_err() {
            // Not the error, which names the document's folder (coding standards §6).
            tracing::warn!("the author's place could not be stored; the document closes");
            self.write_failed = true;
            return false;
        }
        self.set_place(place);
        true
    }

    /// Takes in `place`, which the folder keeps, as where who is signed in works.
    fn set_place(&mut self, place: AuthorPlace) {
        if let Some(signed_in) = self.signed_in_mut() {
            signed_in.place = place;
        }
    }

    /// Each window is told whether the device is connected and apart now (D3164, D3129).
    pub(super) fn tell_connected(&self, output: &mut HostOutput) {
        let event = WindowEvent::Connected {
            connected: self.connected(),
            apart: self.waits_for_others(),
        };
        self.tell_windows(output, &event);
    }

    /// `event` for each window attached.
    pub(super) fn tell_windows(&self, output: &mut HostOutput, event: &WindowEvent) {
        output
            .windows
            .extend(self.windows.iter().map(|&window| (window, event.clone())));
    }
}

/// Where others wrote since the devices last met.
#[derive(Default)]
pub(super) struct OthersWrote {
    /// The branch of the first step that main does not have, and its author.
    pub(super) off_main: Option<(Dot, AuthorId)>,
    /// The author of the first step that main has.
    pub(super) on_main: Option<AuthorId>,
}
