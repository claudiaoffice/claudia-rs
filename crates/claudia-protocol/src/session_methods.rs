//! The methods of M2 (protocol 4, part 3c): their parameters and answers. A method without parameters takes
//! [`Empty`](crate::empty::Empty).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::composes::AppState;
use crate::handshake::App;
use crate::ids::{BranchId, Role, StepId, User, Version};
use crate::nullable::Nullable;
use crate::region::Region;
use crate::session::{Checkpoint, LogEntry};

/// `ping`'s answer: where this window is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Where {
    /// The state it has reached.
    pub version: Version,
    /// The line it works on.
    pub branch: BranchId,
}

/// `set_locale`: the language of the window's interface; the answer says it as understood.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Locale {
    /// A language tag, as `de-CH`.
    pub locale: String,
}

/// `snapshot`'s and `peek_branch`'s answer: the whole state of the app on a line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    /// The state reached.
    pub version: Version,
    /// The line.
    pub branch: BranchId,
    /// The app.
    pub app: App,
    /// The version of the state's shape.
    pub state_schema: u32,
    /// The state.
    pub state: AppState,
}

/// `peek_branch`: which line to look at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PeekBranch {
    /// The line.
    pub branch: BranchId,
}

/// `peek_revision`: which step to look at, and whether with the state after it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PeekRevision {
    /// The step.
    pub step: StepId,
    /// Send the state after it too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<bool>,
}

/// `peek_revision`'s answer: a step, what it touched, and the state after it if asked for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Revision {
    /// The step.
    pub step: StepId,
    /// Its entry in the history.
    pub entry: LogEntry,
    /// What it touched.
    pub focus: Vec<Region>,
    /// The app.
    pub app: App,
    /// The version of the state's shape, with the state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state_schema: Option<u32>,
    /// The state after the step, if asked for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<AppState>,
}

/// `log`: how many of the newest entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LogLimit {
    /// 1 to 5000; none: 200.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1, max = 5000))]
    pub limit: Option<u32>,
}

/// `chat_log`: how many of the newest messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChatLimit {
    /// How many; none: all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

/// How the ai answers a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AiMode {
    /// It changes the document.
    Act,
    /// It proposes changes.
    Propose,
}

/// `chat`: a message; `@user message` for one person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Chat {
    /// What it says.
    pub text: String,
    /// How the ai answers it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai_mode: Option<AiMode>,
}

/// `save_checkpoint`: what to call it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SaveCheckpoint {
    /// Its name; none: claudia names it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// `save_checkpoint`'s answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Saved {
    /// Whether one was saved: not when nothing changed since the last.
    pub saved: bool,
    /// The one saved.
    #[schemars(with = "Nullable<Checkpoint>")]
    pub checkpoint: Option<Checkpoint>,
}

/// `discard_side_history`'s answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Discarded {
    /// The branches removed, which nobody worked on.
    pub discarded: Vec<BranchId>,
}

/// `undo`'s and `redo`'s answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Undone {
    /// Whether there was a step to undo or redo.
    pub applied: bool,
    /// The state reached; none: nothing was applied.
    #[schemars(with = "Nullable<Version>")]
    pub version: Option<Version>,
    /// Whether the step waits behind a lock (D3012).
    pub waiting: bool,
}

/// `presence` and `lock`: the parts of the document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Regions {
    /// The parts (P2P design, decision 23).
    pub regions: Vec<Region>,
}

/// How somebody on the list of `roster` stands (D3195).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RosterState {
    /// A user of the document.
    User,
    /// A user of the document, whose one-time code somebody else used after them, who was not let in.
    UserCodeTriedAgain,
    /// Invited, and has not opened the document yet.
    Invited,
    /// Came in with their code, and waits for a device of the owner to confirm them.
    Unconfirmed,
    /// Invited; the code was used on two devices, and nobody was let in.
    CodeUsedTwice,
}

/// One person of `roster`'s answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RosterEntry {
    /// Who.
    pub user: User,
    /// What they may do.
    pub role: Role,
    /// How they stand.
    pub state: RosterState,
}

/// `add_user`: whom an owner invites (D3195).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddUser {
    /// What they will be called, for good.
    pub user: User,
    /// What they may do: `editor` or `viewer`.
    pub role: Role,
}

/// `new_code`: who gets a new one-time code. The older ones stop working.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NewCode {
    /// Who, as `roster` calls them: somebody invited who is no user yet.
    pub user: User,
}

/// `add_user`'s and `new_code`'s answer.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CodeMade {
    /// The one-time code, as it is shown. The core keeps it nowhere: it is told this once.
    pub code: String,
}

impl std::fmt::Debug for CodeMade {
    /// Leaves everything out, so that no name, password or code reaches a log.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CodeMade").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_code_made_is_not_printed() {
        let code = "K7QM-4PXR".to_owned();
        assert_eq!(format!("{:?}", CodeMade { code }), "CodeMade { .. }");
    }

    #[test]
    fn undo_with_nothing_to_undo_names_no_version() {
        let undone = Undone {
            applied: false,
            version: None,
            waiting: false,
        };
        assert_eq!(
            serde_json::to_value(undone).unwrap(),
            json!({"applied": false, "version": null, "waiting": false})
        );
    }

    #[test]
    fn a_step_is_peeked_at_by_its_id() {
        let peek: PeekRevision = serde_json::from_value(json!({"step": "d1:12"})).unwrap();
        assert_eq!(peek.step, StepId("d1:12".to_owned()));
        assert!(serde_json::from_value::<PeekRevision>(json!({"revision": "main:12"})).is_err());
    }

    #[test]
    fn the_log_says_its_bounds_in_the_schema() {
        let schema = schemars::schema_for!(LogLimit).to_value();
        assert_eq!(schema["properties"]["limit"]["minimum"], json!(1));
        assert_eq!(schema["properties"]["limit"]["maximum"], json!(5000));
    }
}
