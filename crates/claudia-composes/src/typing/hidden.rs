//! A command that names a character the text does not hold: the author's own, hidden behind a claim that won, or none
//! at all (D3120, "A lost lock"; Taiga #1200).

use claudia_core::replication::{Dot, MakeError, Pending, Replica, SessionChar};
use claudia_core::storage::Store;

use super::{ReplaceTextCommand, TextTyping, TypingFailure, dots_not_in};

impl TextTyping {
    /// Why `command` is refused for a dot it names that the text does not hold, the live session aside, as by
    /// [`TextTyping::replace_text`] beyond the live session; `None` when the text holds each. The document host asks it
    /// before another window's edit takes the lock over, which an edit that is not made must not do (D3120).
    pub fn refusal_beyond_session<S: Store>(
        &self,
        replica: &mut Replica<S>,
        command: &ReplaceTextCommand,
    ) -> Option<TypingFailure<S::Error>> {
        let missing = self.read(replica, &command.sequence, |text| dots_not_in(command, text));
        (!missing.is_empty()).then(|| self.refusal(replica, command, &missing))
    }

    /// Why `command` is refused, `missing` being the characters it names that are not here. When each is a character
    /// of its author's own step hidden behind someone's claim, the author's windows draw it, marked as pending, with
    /// the winner's mark on it: the command is held by the claim the first of them waits for, as the branch reports it
    /// pending (D3063), which is protocol 4's `locked`, as in the race D3120 refuses. Otherwise it names a character
    /// not here (`not_found`).
    pub(super) fn refusal<S: Store>(
        &self,
        replica: &mut Replica<S>,
        command: &ReplaceTextCommand,
        missing: &[SessionChar],
    ) -> TypingFailure<S::Error> {
        let view = replica.author_branch_view(&self.branch, command.author);
        let pending_step_of = |character: &SessionChar| {
            let SessionChar::Dot(dot) = *character else {
                return None;
            };
            view.text(&command.sequence).filter(|text| text.contains(dot))?;
            view.hidden_step_of(dot)
        };
        let steps: Option<Vec<Dot>> = missing.iter().map(pending_step_of).collect();
        let first = steps.and_then(|steps| steps.first().copied());
        let hiding_claim = first.and_then(|step| match replica.branch(&self.branch).pending().get(&step) {
            Some(&Pending::Hidden { claim }) => Some(claim),
            Some(Pending::After { .. }) | None => None,
        });
        match hiding_claim {
            Some(claim) => TypingFailure::Make(MakeError::Held { claim }),
            None => TypingFailure::NotFound,
        }
    }
}
