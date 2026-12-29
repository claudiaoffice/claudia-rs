//! The document host's core, for who may write (D3209): what counts here of what comes, and what happens as that changes.

use claudia_core::people::{People, Writers};
use claudia_core::replication::{LockEntry, Primitives, Rights, Step};
use claudia_core::storage::Store;

use super::signing_in::SignedIn;
use super::{DocumentHost, HostNow, HostOutput, ShownTextChange};
use crate::host::WindowEvent;

/// Whose steps, claims and releases count on this device.
#[derive(Debug, Clone, Copy)]
pub(super) enum Counts<'a> {
    /// Everybody's, while the document is locked: nobody is shown it, and it is judged once somebody signs in.
    Everybodys,
    /// Those of whom the document's people let write.
    Of(Writers<'a>),
}

impl<'a> Counts<'a> {
    /// What counts where `signed_in` is, if somebody is.
    pub(super) fn of(signed_in: Option<&'a SignedIn>) -> Self {
        signed_in.map_or(Self::Everybodys, |signed_in| {
            Self::Of(Writers::new(&signed_in.people, Some(signed_in.user)))
        })
    }
}

impl Rights<Primitives> for Counts<'_> {
    fn allows(&self, step: &Step<Primitives>) -> bool {
        match self {
            Self::Everybodys => true,
            Self::Of(writers) => writers.allows(step),
        }
    }

    fn allows_lock(&self, entry: &LockEntry) -> bool {
        match self {
            Self::Everybodys => true,
            Self::Of(writers) => Rights::<Primitives>::allows_lock(writers, entry),
        }
    }
}

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// The people of the document were `before` and are others now, at `now`: the history is judged again when it changes who
    /// counts, and the windows are told, after what is in `output`. The live session ends first, as what it holds and where it
    /// stands is of the text before.
    pub(super) fn follow_the_people(
        &mut self,
        before: Option<&People>,
        mut output: HostOutput,
        now: HostNow,
    ) -> HostOutput {
        let (Some(before), Some(user)) = (before, self.user()) else {
            return output;
        };
        let was_out = before.out(user).is_some();
        let counted = Writers::new(before, Some(user)).all();
        let count = self
            .people()
            .map_or_default(|people| Writers::new(people, Some(user)).all());
        if count != counted {
            if let Some((sessions, mut parts)) = self.parts() {
                // A failure closes the document (D3093).
                let _ended_or_failed = sessions.end_live(&mut parts, &mut output, now);
            }
            if self.replica.judge_again(&Counts::of(self.signed_in.as_ref())) {
                self.list_no_refused_steps();
            }
            let new = count
                .keys()
                .filter(|author| !counted.contains_key(author) && **author != user);
            self.note_branches_of(&new.copied().collect(), &mut output);
        }
        // What waited for who is signed in to count on every device: here they counted before, so `count` may be the same.
        self.settle_what_was_met(&mut output, now);
        self.go_on_alone(&mut output, now);
        self.release_dead_claims(&mut output, now);
        self.tell_windows(&mut output, &WindowEvent::PeopleListed);
        if let Some(why) = self.why_out().filter(|_| !was_out) {
            self.tell_windows(&mut output, &WindowEvent::Out(why));
        }
        self.finish(output, now, ShownTextChange::Any { cause: None })
    }
}
