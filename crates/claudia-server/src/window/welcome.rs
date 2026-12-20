//! Protocol 4's welcome (part 3b) for the first P2P cut, made from the document host's (Taiga #1046, D3113): the
//! author's name from the settings, the window's id, the colour, and the other windows of the author.

use claudia_core::replication::{AuthorId, VersionVector};
use claudia_protocol::handshake::{App, Limits, PROTOCOL, ProtocolVersion, Welcome};
use claudia_protocol::ids::{BranchId, ConnectionId, Role, User, Version};
use claudia_protocol::session::Person;

use crate::host::{AttachedWindow, WindowEvent, WindowId};

/// The most characters one request may put in, as protocol 3 allowed (its `limits`).
pub(super) const MAX_TEXT: u32 = 32_767;

/// The language the device speaks to a window that names none.
const LOCALE: &str = "en";

/// The colours an author is drawn in, picked by the author's id: protocol 3's, until people are #1061's.
const COLOURS: [&str; 3] = ["#d6477a", "#2f7ec4", "#3d9a4f"];

/// The welcome for `window`, as the hello with `locale` asked; `created` when that hello made the document. Every
/// window of this device is the author's, named `author_name` (D3086).
pub(super) fn welcome(window: &AttachedWindow, author_name: &str, locale: Option<String>, created: bool) -> Welcome {
    let host = window.welcome();
    let user = User(author_name.to_owned());
    // The device's author is the first present (D3113).
    let author = host.present.first();
    let color = colour(author.map_or(AuthorId(0), |present| present.author)).to_owned();
    let people = author
        .into_iter()
        .flat_map(|present| present.windows.iter().copied())
        .filter(|other| *other != window.id())
        .map(|other| Person {
            id: connection_id(other),
            user: user.clone(),
            color: color.clone(),
        })
        .collect();
    Welcome {
        protocol: ProtocolVersion,
        supported: vec![PROTOCOL],
        user,
        role: Role::Owner,
        doc: window.document().to_string(),
        app: App::Composes,
        branch: main_branch(),
        version: version(window.version_vector()),
        id: connection_id(window.id()),
        color,
        locale: locale.unwrap_or_else(|| LOCALE.to_owned()),
        people,
        presence: Vec::new(),
        checkpoints: Vec::new(),
        limits: Limits { max_text: MAX_TEXT },
        created,
        connected: host.connected,
        apart: host.apart,
    }
}

/// What `window` is shown of the device's other windows as it attaches, as the events that follow its welcome: where
/// they are, then the words they hold, then what is typed in them (D3133), each only when there is any (D3107), as the
/// window starts from none.
pub(super) fn presence_events(window: &AttachedWindow) -> Vec<WindowEvent> {
    let host = window.welcome();
    let people = (!host.people.is_empty()).then(|| WindowEvent::People(host.people.clone()));
    let held = (!host.held.is_empty()).then(|| WindowEvent::Held(host.held.clone()));
    let previews = (!host.previews.is_empty()).then(|| WindowEvent::Previews(host.previews.clone()));
    people.into_iter().chain(held).chain(previews).collect()
}

/// Main, the one branch a window works on in the cut (offline branches are #1063's).
pub(super) fn main_branch() -> BranchId {
    BranchId("main".to_owned())
}

/// The window's id as protocol 4's connection id. A document host counts its windows from 0; one that has seen more
/// than 4 294 967 296 windows in one run names the later ones all alike.
pub(super) fn connection_id(window: WindowId) -> ConnectionId {
    ConnectionId(u32::try_from(window.number()).unwrap_or(u32::MAX))
}

/// The colour of `author`.
fn colour(author: AuthorId) -> &'static str {
    let index = usize::try_from(author.0 % COLOURS.len() as u64).unwrap_or(0);
    COLOURS.get(index).copied().unwrap_or(COLOURS[0])
}

/// A version vector as protocol 4's opaque `Version` (D3010): each opening that has steps, as 16 lowercase hexadecimal
/// digits (D3110), `:` and its last counter in decimal, in the openings' order, joined by `,`. Empty before any step.
pub(super) fn version(version_vector: &VersionVector) -> Version {
    // The kernel's version vector says its entries only through serde: a map from each opening's number to its last
    // counter, written here as JSON, whose keys are the numbers in decimal.
    let entries: std::collections::BTreeMap<u64, u64> = serde_json::to_value(version_vector)
        .ok()
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default();
    let parts: Vec<String> = entries
        .into_iter()
        .map(|(opening, last)| format!("{opening:016x}:{last}"))
        .collect();
    Version(parts.join(","))
}

#[cfg(test)]
mod tests {
    use claudia_core::replication::{AllowAll, AuthorId, Key, OpeningId, Primitive, Primitives, Replica};
    use claudia_core::storage::MemoryStore;

    use super::*;

    #[test]
    fn a_version_names_each_opening_in_hexadecimal_and_its_last_counter() {
        let mut replica = Replica::open(OpeningId::from_random(0x4d), MemoryStore::default(), &AllowAll).unwrap();
        assert_eq!(version(replica.history().version_vector()), Version(String::new()));
        let typing = Primitives(vec![Primitive::Insert {
            sequence: Key::of_document("text"),
            after: None,
            text: "ab".to_owned(),
        }]);
        replica.create(AuthorId(1), 0, typing, &AllowAll).unwrap();
        let last = replica.history().version_vector().last(OpeningId::from_random(0x4d));
        assert_eq!(
            version(replica.history().version_vector()),
            Version(format!("000000000000004d:{last}"))
        );
        assert!(last > 0);
    }

    #[test]
    fn each_author_has_one_of_the_colours() {
        assert_eq!(colour(AuthorId(0)), "#d6477a");
        assert_eq!(colour(AuthorId(4)), "#2f7ec4");
        assert_eq!(colour(AuthorId(5)), "#3d9a4f");
        assert_eq!(colour(AuthorId(u64::MAX)), "#d6477a");
    }
}
