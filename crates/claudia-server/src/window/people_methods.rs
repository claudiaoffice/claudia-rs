//! The methods about who may work on a document: `roster` (Taiga #1215), `add_user` and `new_code` (Taiga #1214).

use axum::extract::ws::WebSocket;
use claudia_core::people::{InvitationState, Role};
use claudia_core::storage::Store;
use claudia_protocol::errors::ErrorCode;
use claudia_protocol::ids::User;
use claudia_protocol::session_events::WhyOut;
use claudia_protocol::session_methods::{AddUser, CodeMade, NewCode, RosterEntry, RosterState};
use serde_json::Value;

use super::dispatch::{Gone, awaiting, error};
use super::methods::{Answer, parameters, result};
use super::welcome::role;
use crate::Error;
use crate::documents::Documents;
use crate::host::{AttachedWindow, Invitee, ListedPerson};

/// `roster`: the users of the document, the first owner before the others, then who is invited, as its people records have them
/// (D3197).
pub(super) async fn roster(socket: &mut WebSocket, window: &mut AttachedWindow) -> Result<Answer, Gone> {
    let people = window.listed_people();
    let Some(people) = awaiting(socket, window, people).await? else {
        return Ok(Err(error(ErrorCode::Restarted, "the document closed; connect again")));
    };
    let entries = people.into_iter().map(|person| RosterEntry {
        state: state(&person),
        role: role(person.role),
        user: User(person.name),
    });
    Ok(result(&entries.collect::<Vec<_>>()))
}

fn state(person: &ListedPerson) -> RosterState {
    match person.invited {
        None if person.code_tried_again => RosterState::UserCodeTriedAgain,
        None => RosterState::User,
        Some(InvitationState::Open) => RosterState::Invited,
        Some(InvitationState::Unconfirmed) => RosterState::Unconfirmed,
        Some(InvitationState::UsedTwice) => RosterState::CodeUsedTwice,
    }
}

/// `add_user`: invites somebody, and tells their one-time code (D3195).
pub(super) async fn add_user<S: Store + Send + 'static>(
    socket: &mut WebSocket,
    window: &mut AttachedWindow,
    documents: &Documents<S>,
    params: Value,
) -> Result<Answer, Gone>
where
    S::Error: Send + Sync + 'static,
{
    match parameters(params) {
        Ok(AddUser { user: User(name), role }) => {
            let role = match role {
                claudia_protocol::ids::Role::Owner => Role::Owner,
                claudia_protocol::ids::Role::Editor => Role::Editor,
                claudia_protocol::ids::Role::Viewer => Role::Viewer,
            };
            invite(socket, window, documents, Invitee::New { name, role }).await
        }
        Err(refused) => Ok(Err(refused)),
    }
}

/// `new_code`: a new one-time code for somebody invited, whose older ones stop working.
pub(super) async fn new_code<S: Store + Send + 'static>(
    socket: &mut WebSocket,
    window: &mut AttachedWindow,
    documents: &Documents<S>,
    params: Value,
) -> Result<Answer, Gone>
where
    S::Error: Send + Sync + 'static,
{
    match parameters(params) {
        Ok(NewCode { user: User(name) }) => invite(socket, window, documents, Invitee::Again(name)).await,
        Err(refused) => Ok(Err(refused)),
    }
}

/// Invites `invitee`; the window gets its events while the code is made.
async fn invite<S: Store + Send + 'static>(
    socket: &mut WebSocket,
    window: &mut AttachedWindow,
    documents: &Documents<S>,
    invitee: Invitee,
) -> Result<Answer, Gone>
where
    S::Error: Send + Sync + 'static,
{
    let made = documents.invite(window.people_requests(), invitee);
    Ok(match awaiting(socket, window, made).await? {
        Ok(code) => result(&CodeMade {
            code: code.shown().to_string(),
        }),
        Err(refused) => {
            let code = match refused {
                Error::NotAllowed => ErrorCode::Forbidden,
                Error::NameTaken => ErrorCode::NameTaken,
                Error::NobodyInvited => ErrorCode::NotFound,
                Error::NoUserName => ErrorCode::BadRequest,
                Error::StoreFailed => ErrorCode::NotSaved,
                Error::DocumentHostEnded => ErrorCode::Restarted,
                _ => ErrorCode::Internal,
            };
            // Each says no name and no file: those that could are none an invitation gives.
            Err(error(code, refused.to_string()))
        }
    })
}

/// `why` as protocol 4 names it.
pub(super) fn why_out(why: claudia_core::people::WhyOut) -> WhyOut {
    match why {
        claudia_core::people::WhyOut::UsedTwice => WhyOut::CodeUsedTwice,
        claudia_core::people::WhyOut::TakenByAnother => WhyOut::CodeUsedByAnother,
        claudia_core::people::WhyOut::Replaced => WhyOut::CodeReplaced,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_roster_says_how_each_person_stands() {
        for (invited, code_tried_again, stands) in [
            (None, false, RosterState::User),
            (None, true, RosterState::UserCodeTriedAgain),
            (Some(InvitationState::Open), false, RosterState::Invited),
            (Some(InvitationState::Unconfirmed), false, RosterState::Unconfirmed),
            (Some(InvitationState::UsedTwice), false, RosterState::CodeUsedTwice),
        ] {
            let person = ListedPerson {
                name: "Ben".to_owned(),
                role: Role::Editor,
                invited,
                code_tried_again,
            };
            assert_eq!(state(&person), stands, "{person:?}");
        }
    }
}
