//! The typing as the device goes apart and meets again (D3120, "Apart"; Taiga #1063): moved onto its offline branch,
//! where sessions claim nothing; back on main or on its kept branch, claiming again; and where it was after a restart.

use std::collections::{BTreeMap, BTreeSet};

use claudia_core::replication::{AllowAll, Branch, Dot, Replica, Step};
use claudia_core::storage::Store;

use super::{HostNow, HostOutput, HostParts, Sessions};

impl Sessions {
    /// The device has gone apart onto `offline` (D3120, "Apart"): the live session is saved onto it, then ended there,
    /// its claim released where it was; later sessions go on `offline` and claim nothing. `offline` is `From(H)`, H
    /// being [`Sessions::offline_heads`], or the branch the author is kept on. Storing that the device is apart, before
    /// this, is the document host's (step 1 of D3120's order). Apart already, it does nothing.
    pub(in crate::host::document_host) fn go_apart<S: Store>(
        &mut self,
        parts: &mut HostParts<'_, S>,
        offline: Branch,
        now: HostNow,
    ) -> HostOutput {
        let mut output = HostOutput::default();
        if !self.typing.claims() {
            return output;
        }
        match self
            .typing
            .go_apart(parts.replica, offline, now.wall_seconds, &AllowAll)
        {
            Ok(ending) => self.ending(parts, &mut output, ending),
            Err(error) => {
                self.failed(parts, &mut output, *error);
            }
        }
        output
    }

    /// Main's heads, with the last dot of each of this author's steps pending on main, so that the offline branch
    /// shows them (D3120).
    pub(in crate::host::document_host) fn offline_heads<S: Store>(&self, replica: &mut Replica<S>) -> BTreeSet<Dot> {
        let pending: BTreeMap<_, _> = replica.main().pending();
        let mut heads = replica.main().heads().clone();
        heads.extend(
            replica
                .history()
                .steps()
                .iter()
                .filter(|step| step.author == self.author && pending.contains_key(&step.id))
                .map(Step::last),
        );
        heads
    }

    /// Ends the live session, if any, before the meeting decides (D3120), so that its result does not land after a
    /// merge. Returns whether it ended: a failure closes the document (D3093).
    pub(in crate::host::document_host) fn end_live<S: Store>(
        &mut self,
        parts: &mut HostParts<'_, S>,
        output: &mut HostOutput,
        now: HostNow,
    ) -> bool {
        self.end(parts, output, now).is_ok()
    }

    /// The device met again: its typing goes on `branch`, claiming again (D3061). The live session ended before.
    pub(in crate::host::document_host) fn come_back<S: Store>(
        &mut self,
        parts: &mut HostParts<'_, S>,
        branch: Branch,
        now: HostNow,
    ) -> HostOutput {
        let mut output = HostOutput::default();
        match self
            .typing
            .come_back(parts.replica, branch, now.wall_seconds, &AllowAll)
        {
            Ok(ending) => self.ending(parts, &mut output, ending),
            Err(error) => {
                self.failed(parts, &mut output, *error);
            }
        }
        output
    }
}
