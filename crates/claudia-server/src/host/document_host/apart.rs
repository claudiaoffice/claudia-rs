//! Offline and back (Taiga #1063): when the device counts itself apart for the document (the design skeleton's Q1: no
//! connection caught up for 1 s, once the document met another device here), going apart in D3120's order, and the
//! meeting decision when a connection catches up again (Q3): on the two first haves, both wrote when each holds a step
//! the other lacks. Then each device stays on its branch, unmerged (#1099); otherwise each merges its own offline
//! branch into main. Where the author works is kept in the document's folder (`place.toml`, Q5).

use claudia_core::replication::{AllowAll, AuthorId, Branch, Dot, MakeError, Primitives, VersionVector};
use claudia_core::storage::Store;

use super::{DocumentHost, HostNow, HostOutput, MadeHere, ShownTextChange};
use crate::host::connections::{ConnectionKey, FirstHaves};
use crate::host::{KnownBranches, OtherWrote, WindowEvent};
use crate::program::{ApartBranch, AuthorPlace, OtherBranch, PlaceBranch};

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Whether the device waits to count itself apart: the document met another device here, it is not apart, and
    /// no connection of it is caught up. The document host's task tells [`DocumentHost::grace_over`] once this has
    /// held for the grace, 1 s, on its monotonic clock (Q1), so that a blip does not fork the text.
    #[must_use]
    pub fn waits_to_go_apart(&self) -> bool {
        self.place.has_met && self.place.apart.is_none() && !self.connected()
    }

    /// Whether the device counts itself apart (Q1, D3129).
    #[must_use]
    pub fn is_apart(&self) -> bool {
        self.place.apart.is_some()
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
        if self.is_apart() {
            return output;
        }
        let apart = match self.place.branch {
            PlaceBranch::Kept { .. } => ApartBranch::OnKept,
            PlaceBranch::Main | PlaceBranch::Merging { .. } => ApartBranch::FromMain {
                from: self.offline_start(),
                started: None,
            },
        };
        let mut place = self.place.clone();
        place.apart = Some(apart);
        if !self.keep_place(place) {
            return self.finish(output, now, ShownTextChange::Any { cause: None });
        }
        let offline = self.offline_branch();
        let (sessions, mut parts) = self.parts();
        output = sessions.go_apart(&mut parts, offline, now);
        self.tell_connected(&mut output);
        self.finish(output, now, ShownTextChange::Any { cause: None })
    }

    /// What an offline branch not started yet starts from: main's heads as they are now, with the author's own steps
    /// pending there. The branch waiting to be merged is in the new one too, so that its words stay shown and the merge
    /// at the next meeting brings both in.
    fn offline_start(&mut self) -> std::collections::BTreeSet<Dot> {
        let mut from = self.sessions.offline_heads(&mut self.replica);
        if let PlaceBranch::Merging { offline } = self.place.branch {
            from.extend(self.replica.branch(&Branch::Id(offline)).heads().iter().copied());
        }
        from
    }

    /// A connection caught up at `now`: the document has met another device (Q1), and the device is connected
    /// (D3164). The first one after the device was apart decides on its two first haves (Q3).
    pub(super) fn met(&mut self, connection: ConnectionKey, was_connected: bool, now: HostNow) -> HostOutput {
        let mut output = HostOutput::default();
        if !self.place.has_met {
            let mut place = self.place.clone();
            place.has_met = true;
            // Somebody wrote in a copy of the file while the author wrote here, on main, never apart (D3226).
            let first = self.first_haves(connection).filter(both_wrote);
            let told = first.and_then(|first| self.note_other(&first, &mut place));
            if self.keep_place(place)
                && let Some(told) = told
            {
                self.tell_windows(&mut output, &told);
            }
        }
        // Before the meeting merges: a claim that came with the file would refuse the merge, or hide it (D3228).
        self.let_go_what_came_with_the_file(connection, now, &mut output);
        let was_apart = self.is_apart();
        if was_apart {
            self.meet(connection, now, &mut output);
        }
        if !was_connected || was_apart != self.is_apart() {
            self.tell_connected(&mut output);
        }
        output
    }

    /// Releases the claims the document's file held when it came from elsewhere, as `connection` is the first to catch up
    /// since (D3228): those of other openings with no release that this end's first have on it holds, so not what this
    /// catch-up brought, and whose opening is not present. A crash before the place is stored releases nothing twice.
    fn let_go_what_came_with_the_file(&mut self, connection: ConnectionKey, now: HostNow, output: &mut HostOutput) {
        if !self.place.came_as_a_file {
            return;
        }
        let Some(first) = self.first_haves(connection) else {
            return;
        };
        let left: Vec<Dot> = self
            .unreleased_claims()
            .into_iter()
            .map(|(_, claim)| claim)
            .filter(|claim| claim.opening != self.folder.opening() && !self.is_present(claim.opening))
            .filter(|&claim| first.ours.locks.contains(claim))
            .collect();
        self.release_claims(left, output, now);
        if self.write_failed {
            return;
        }
        let mut place = self.place.clone();
        place.came_as_a_file = false;
        self.keep_place(place);
    }

    /// Ends the live session while the device is apart, before a connection takes this end's first have: the words
    /// of a session not yet ended are in no step, so a have taken before would miss them (Taiga #1063).
    pub(super) fn end_live_while_apart(&mut self, now: HostNow) -> HostOutput {
        let mut output = HostOutput::default();
        if !self.is_apart() {
            return output;
        }
        let (sessions, mut parts) = self.parts();
        if !sessions.end_live(&mut parts, &mut output, now) {
            return output;
        }
        self.finish(output, now, ShownTextChange::Any { cause: None })
    }

    /// The meeting decision on `connection`'s first haves (Q3): the live session ends first (D3120); if both wrote,
    /// each stays on its branch, unmerged, and the windows are told of the other's (#1099, Q7); otherwise the offline
    /// branch, if started, is merged into main. A device apart on its kept branch decides nothing (Q5).
    fn meet(&mut self, connection: ConnectionKey, now: HostNow, output: &mut HostOutput) {
        let Some(first) = self.first_haves(connection) else {
            // A connection sends its have before its catch-up, so a caught up comes after it: not from an honest peer.
            tracing::warn!("a connection caught up without a first have; the device stays apart");
            return;
        };
        let (sessions, mut parts) = self.parts();
        if !sessions.end_live(&mut parts, output, now) {
            return;
        }
        let started = match (&self.place.apart, self.sessions.branch()) {
            (Some(ApartBranch::FromMain { .. }), Branch::Id(started)) => Some(*started),
            _ => None,
        };
        let mut place = self.place.clone();
        place.apart = None;
        let from_main = matches!(self.place.apart, Some(ApartBranch::FromMain { .. }));
        if from_main && both_wrote(&first) {
            if let Some(started) = started {
                place.branch = PlaceBranch::Kept { branch: started };
            }
            if let Some(told) = self.note_other(&first, &mut place) {
                self.tell_windows(output, &told);
            }
        } else if let Some(offline) = started {
            place.branch = PlaceBranch::Merging { offline };
        }
        if !self.keep_place(place) {
            return;
        }
        let branch = self.place_branch();
        let (sessions, mut parts) = self.parts();
        let back = sessions.come_back(&mut parts, branch, now);
        absorb(output, back);
        self.merge_if_waiting(now, output);
    }

    /// Notes in `place` the branch the other device wrote on while apart, by the two `first` haves of the connection, and
    /// returns what the windows are told of it; `None` when it is main and the author is on main too.
    fn note_other(&self, first: &FirstHaves, place: &mut AuthorPlace) -> Option<WindowEvent> {
        let on_main = matches!(place.branch, PlaceBranch::Main | PlaceBranch::Merging { .. });
        let main = self.replica.history().creating_step();
        let (branch, author) = self
            .others_branch(first)
            .filter(|&(theirs, _)| !(on_main && Some(theirs) == main))?;
        let other = OtherBranch {
            branch,
            author: Some(author),
            author_name: self.peer_author_name(author),
        };
        if !place.others.iter().any(|noted| noted.branch == branch) {
            place.others.push(other.clone());
        }
        Some(WindowEvent::OtherWroteApart(self.other_wrote(&other)))
    }

    /// The branch the other device wrote on while apart, by the steps its first have holds that this one's lacks:
    /// the branch of the first of them not on main, or main when all are (Q7, D3130).
    fn others_branch(&self, first: &FirstHaves) -> Option<(Dot, AuthorId)> {
        let main = self.replica.history().creating_step();
        let lacking = |id: Dot| first.theirs.steps.contains(id) && !first.ours.steps.contains(id);
        let branches: Vec<(Dot, AuthorId)> = self
            .replica
            .history()
            .steps()
            .iter()
            .filter(|step| lacking(step.id))
            .map(|step| (step.branch, step.author))
            .collect();
        branches
            .iter()
            .copied()
            .find(|&(branch, _)| Some(branch) != main)
            .or_else(|| branches.first().copied())
    }

    /// Names the other branches noted without a name once a presence names their authors (D3162), and tells the
    /// windows each note again, now with the name.
    pub(super) fn name_others(&mut self, output: &mut HostOutput) {
        let mut place = self.place.clone();
        let mut named = Vec::new();
        for other in &mut place.others {
            if other.author_name.is_none()
                && let Some(name) = other.author.and_then(|author| self.peer_author_name(author))
            {
                other.author_name = Some(name);
                named.push(other.clone());
            }
        }
        if named.is_empty() || !self.keep_place(place) {
            return;
        }
        for other in &named {
            let told = WindowEvent::OtherWroteApart(self.other_wrote(other));
            self.tell_windows(output, &told);
        }
    }

    /// What `branches` lists (Taiga #1063): the author's own branch, and the branches others wrote while apart, as the
    /// place keeps them, so that they survive a reload and a restart (the owner, 2026-12-20).
    #[must_use]
    pub fn branches(&self) -> KnownBranches {
        let own = match (&self.place.apart, &self.place.branch) {
            (Some(ApartBranch::FromMain { started, .. }), _) => *started,
            (_, PlaceBranch::Kept { branch }) => Some(*branch),
            (_, PlaceBranch::Main | PlaceBranch::Merging { .. }) => None,
        };
        KnownBranches {
            own,
            others: self.place.others.iter().map(|other| self.other_wrote(other)).collect(),
        }
    }

    /// `other` as its note names it: of kind main when it is main's (the owner, 2026-12-20).
    fn other_wrote(&self, other: &OtherBranch) -> OtherWrote {
        OtherWrote {
            branch: other.branch,
            author_name: other.author_name.clone(),
            on_main: self.replica.history().creating_step() == Some(other.branch),
        }
    }

    /// Merges the author's offline branch into main while the place says it waits to (D3027 as amended): one step,
    /// which waits while a claim on main touches what it brings in (D3065), and is made again after each command,
    /// so at that claim's release.
    pub(super) fn merge_if_waiting(&mut self, now: HostNow, output: &mut HostOutput) {
        let PlaceBranch::Merging { offline } = self.place.branch else {
            return;
        };
        if self.is_apart() {
            return;
        }
        let author = self.folder.author();
        let merged = self.replica.merge(
            author,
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
                let mut place = self.place.clone();
                place.branch = PlaceBranch::Kept { branch: offline };
                self.keep_place(place);
                return;
            }
        }
        let mut place = self.place.clone();
        place.branch = PlaceBranch::Main;
        self.keep_place(place);
    }

    /// Where the author types: the offline branch while apart, else their place's branch.
    pub(super) fn offline_branch(&self) -> Branch {
        match &self.place.apart {
            Some(ApartBranch::FromMain {
                started: Some(started), ..
            }) => Branch::Id(*started),
            Some(ApartBranch::FromMain { from, started: None }) => Branch::From(from.clone()),
            Some(ApartBranch::OnKept) | None => self.place_branch(),
        }
    }

    /// The branch the author's work goes on when the device is not apart.
    fn place_branch(&self) -> Branch {
        match self.place.branch {
            PlaceBranch::Kept { branch } => Branch::Id(branch),
            PlaceBranch::Main | PlaceBranch::Merging { .. } => Branch::Main,
        }
    }

    /// Takes in `place`, where the author works as the folder keeps it, once recovery is done, so that an apart H
    /// includes the recovered result (Q1): the typing goes on that branch, claiming nothing while apart. An offline
    /// branch whose first step was made, but not stored as started before a kill, is found again by that step. One not
    /// started starts from main as it is now, as somebody may have put a newer copy of the file in place of the one that
    /// was only read (D3228).
    pub(super) fn resume_place(&mut self, place: AuthorPlace, now: HostNow) -> HostOutput {
        self.place = place;
        if let Some(ApartBranch::FromMain { from, started: None }) = self.place.apart.clone() {
            let apart = match self.started_from(&from) {
                Some(started) => ApartBranch::FromMain {
                    from,
                    started: Some(started),
                },
                None => ApartBranch::FromMain {
                    from: self.offline_start(),
                    started: None,
                },
            };
            if self.place.apart.as_ref() != Some(&apart) {
                let mut place = self.place.clone();
                place.apart = Some(apart);
                self.keep_place(place);
            }
        }
        let branch = self.offline_branch();
        let apart = self.is_apart();
        let (sessions, mut parts) = self.parts();
        if apart {
            sessions.go_apart(&mut parts, branch, now)
        } else {
            sessions.come_back(&mut parts, branch, now)
        }
    }

    /// The first step of this author's offline branch from `from`, if it was made: a step of theirs that starts a
    /// branch of its own on exactly those heads.
    fn started_from(&self, from: &std::collections::BTreeSet<Dot>) -> Option<Dot> {
        let author = self.folder.author();
        self.replica
            .history()
            .steps()
            .iter()
            .find(|step| {
                step.author == author
                    && step.branch == step.id
                    && step.parents.iter().copied().collect::<std::collections::BTreeSet<_>>() == *from
            })
            .map(|step| step.id)
    }

    /// Takes in that the typing started its offline branch: the place stores the branch's first step (D3120).
    pub(super) fn keep_started(&mut self) {
        let Some(ApartBranch::FromMain { from, started: None }) = &self.place.apart else {
            return;
        };
        let Branch::Id(started) = self.sessions.branch() else {
            return;
        };
        let mut place = self.place.clone();
        place.apart = Some(ApartBranch::FromMain {
            from: from.clone(),
            started: Some(*started),
        });
        self.keep_place(place);
    }

    /// Stores `place` and keeps it; when it cannot be stored, the document closes (D3093), said, and the place stays
    /// as it was. Returns whether it was stored.
    fn keep_place(&mut self, place: AuthorPlace) -> bool {
        if let Err(error) = self.folder.keep_place(&place) {
            // Not the error, which names the document's folder (coding standards §6).
            drop(error);
            tracing::warn!("the author's place could not be stored; the document closes");
            self.write_failed = true;
            return false;
        }
        self.place = place;
        true
    }

    /// Each window is told whether the device is connected and apart now (D3164, D3129).
    pub(super) fn tell_connected(&self, output: &mut HostOutput) {
        let event = WindowEvent::Connected {
            connected: self.connected(),
            apart: self.is_apart(),
        };
        self.tell_windows(output, &event);
    }

    /// `event` for each window attached.
    fn tell_windows(&self, output: &mut HostOutput, event: &WindowEvent) {
        output
            .windows
            .extend(self.windows.iter().map(|&window| (window, event.clone())));
    }
}

/// Whether both devices wrote while apart, on the two first haves of the connection (Q3): each holds a step the other
/// lacks.
fn both_wrote(first: &FirstHaves) -> bool {
    let lacks = |one: &VersionVector, other: &VersionVector| !one.includes(other);
    lacks(&first.ours.steps, &first.theirs.steps) && lacks(&first.theirs.steps, &first.ours.steps)
}

/// `more` added to `output`, after what it holds.
fn absorb(output: &mut HostOutput, more: HostOutput) {
    output.windows.extend(more.windows);
    output.connections.extend(more.connections);
    output.made.extend(more.made);
}
