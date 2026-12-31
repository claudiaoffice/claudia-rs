//! How the tests get past signing in without a hello (E18.14): a document host unlocked for somebody, and documents that have
//! a first user with a password. The tests inside the crate use this file too.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use claudia_core::people::{People, PeopleChange, PeopleRecord, PublicKey, PublicKeys, Role};
use claudia_core::replication::{AuthorId, Dot, OpeningId};
use claudia_core::storage::{
    KeySlotHash, MemoryStore, PeopleRecordId, SealedEpochKeys, SealedKeySlot, SealedPeopleRecord, SealedRecordHash,
    Store,
};
use claudia_encrypt::{PasswordCost, sha256};
use claudia_server::Error;
use claudia_server::documents::Documents;
use claudia_server::host::{AttachedWindow, DocumentHost, HostNow, HostOutput};
use claudia_server::program::{DocumentFolder, DocumentId, Settings};
use claudia_server::sealed::{DocumentBytes, PeoplePart, hash_of_line};
use claudia_server::sign_in::Founder;

/// The password of every user of the tests.
pub(crate) const PASSWORD: &str = "Thesis-2027";

/// Each test file that shares this uses a part of it: the rest is named here, so that it doesn't count as dead.
const _: () = {
    let _ = (
        author_called,
        people_of,
        only,
        founders_part,
        founders_people,
        founder,
        founding_author,
        PASSWORD,
    );
    let _ = add_people::<MemoryStore>;
    let _ = window::<MemoryStore>;
    let _ = open_host::<MemoryStore, fn(&DocumentFolder) -> Result<MemoryStore, Error>>;
};

/// The author id of who is called `name`, where no key makes it.
pub(crate) fn author_called(name: &str) -> AuthorId {
    let hash = sha256(name.as_bytes());
    AuthorId(hash.iter().take(4).fold(1, |id, &byte| id << 8 | u64::from(byte)))
}

/// The people of a document that `name` made, in which everybody the tests let write is an editor: Ana, Ben and Cleo, and those
/// under the low numbers the tests give to authors that need no name.
pub(crate) fn people_of(name: &str) -> People {
    let named = ["Ana", "Ben", "Cleo"].map(|name| (author_called(name), name.to_owned()));
    let numbered = (0..32).map(|number| (AuthorId(number), format!("Writer {number}")));
    let others = named.into_iter().chain(numbered).filter(|(_, other)| other != name);
    people_with(name, others)
}

/// The people of a document that `name` made and shares with nobody.
pub(crate) fn only(name: &str) -> People {
    people_with(name, std::iter::empty())
}

/// The people of a document that `name` made, in which each of `others` is an editor.
fn people_with(name: &str, others: impl Iterator<Item = (AuthorId, String)>) -> People {
    let mut records = Records {
        first: PeopleRecordId([1; 32]),
        all: BTreeMap::new(),
    };
    let founded = PeopleChange::Founded {
        document: Dot {
            opening: OpeningId::from_random(1),
            counter: 1,
        },
        user: author_called(name),
        name: name.to_owned(),
        keys: keys(name),
    };
    records.add(1, name, founded);
    for (number, (user, other)) in (0..).zip(others) {
        records.add_editor(name, 10 + 3 * number, user, &other);
    }
    People::of(records.first, &records.all).unwrap_or_else(|| unreachable!("the first record makes an owner"))
}

/// Keys that are no real ones, called `whose`.
fn keys(whose: &str) -> PublicKeys {
    let key = PublicKey(whose.as_bytes().to_vec());
    PublicKeys {
        signing: key.clone(),
        receiving: key,
    }
}

/// People records under the ids of their numbers.
struct Records {
    first: PeopleRecordId,
    all: BTreeMap<PeopleRecordId, PeopleRecord>,
}

impl Records {
    fn add(&mut self, number: u8, signer: &str, change: PeopleChange) -> PeopleRecordId {
        let id = PeopleRecordId([number; 32]);
        let record = PeopleRecord {
            signer: keys(signer).signing,
            knew: self.all.keys().next().copied().into_iter().collect(),
            change,
        };
        self.all.insert(id, record);
        id
    }

    /// `owner` invites `name`, who comes in as `user` and is confirmed, by the records from `number` on.
    fn add_editor(&mut self, owner: &str, number: u8, user: AuthorId, name: &str) {
        let code = format!("the code of {name}");
        let invited = PeopleChange::Invited {
            name: name.to_owned(),
            compared_name: name.to_lowercase(),
            role: Role::Editor,
            user: None,
            keys: keys(&code),
            key_slot: KeySlotHash([number; 32]),
            locator: [number; 32],
            replaces: BTreeSet::new(),
            opens: [].into(),
        };
        let invitation = self.add(number, owner, invited);
        let accepted = PeopleChange::Accepted {
            invitation,
            user,
            keys: keys(name),
            key_slot: KeySlotHash([number + 1; 32]),
            proof: Vec::new(),
            own_entries: [].into(),
        };
        let acceptance = self.add(number + 1, &code, accepted);
        let confirmed = PeopleChange::Confirmed {
            invitation,
            acceptance,
            locks_until: BTreeMap::new(),
        };
        self.add(number + 2, owner, confirmed);
    }
}

/// Opens a document host as the program does, and unlocks it at once for the user called `name`, who made it: with it, what
/// unlocking it made. For tests of what a signed in user does, not of who may.
pub(crate) fn open_host<S: Store, F>(
    name: &str,
    folder: DocumentFolder,
    settings: &Settings,
    now: HostNow,
    open_store: F,
) -> Result<(DocumentHost<S>, HostOutput), Error>
where
    S::Error: Send + Sync + 'static,
    F: FnOnce(&DocumentFolder) -> Result<S, Error>,
{
    let mut host = DocumentHost::open(folder, settings, open_store)?;
    let made = host.unlock(author_called(name), people_of(name), now)?;
    Ok((host, made))
}

/// Ana, who founded the document `document`, and signs in to it with [`PASSWORD`]: the same at every call in one test.
pub(crate) fn founder(document: DocumentId) -> Arc<Founder> {
    static FOUNDERS: LazyLock<Mutex<HashMap<DocumentId, Arc<Founder>>>> = LazyLock::new(Mutex::default);
    let mut founders = FOUNDERS.lock().unwrap_or_else(PoisonError::into_inner);
    let ana = || {
        Founder::of(document, "Ana", PASSWORD, PasswordCost::cheap())
            .unwrap_or_else(|error| unreachable!("the system gives keys: {error}"))
    };
    Arc::clone(founders.entry(document).or_insert_with(|| Arc::new(ana())))
}

/// The people part of `document` as its [`founder`], its one user, reads it: read once in one test.
pub(crate) fn founders_part(document: DocumentId) -> Arc<PeoplePart> {
    static PARTS: LazyLock<Mutex<HashMap<DocumentId, Arc<PeoplePart>>>> = LazyLock::new(Mutex::default);
    let mut parts = PARTS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(part) = parts.get(&document) {
        return Arc::clone(part);
    }
    let founder = founder(document);
    let mut store = MemoryStore::default();
    add_people(&mut store, document);
    let Ok(kept) = store.people();
    let mut part = PeoplePart::new(DocumentBytes::of(document.creating_step()), founder.holder().own);
    part.take_in(&kept);
    let part = Arc::new(part);
    parts.insert(document, Arc::clone(&part));
    part
}

/// The people of `document`, whose one user its [`founder`] is.
pub(crate) fn founders_people(document: DocumentId) -> Option<People> {
    founders_part(document).people(founder(document).holder().first_people_record)
}

/// The author id of the [`founder`] of `document`, who makes its creating step.
pub(crate) fn founding_author(document: DocumentId) -> AuthorId {
    founder(document).holder().user
}

/// Puts the people records and key slots of the [`founder`] of `document` into `store`.
pub(crate) fn add_people<S: Store>(store: &mut S, document: DocumentId)
where
    S::Error: std::fmt::Debug,
{
    let founder = founder(document);
    for bytes in founder.people.epoch_keys.clone() {
        let hash = hash_of_line(&bytes);
        let taken = store.add_epoch_keys(SealedEpochKeys { hash, bytes });
        assert!(taken.is_ok(), "{taken:?}");
    }
    for bytes in founder.people.records.clone() {
        let hash = SealedRecordHash(sha256(&bytes));
        let taken = store.add_people_record(SealedPeopleRecord { hash, bytes });
        assert!(taken.is_ok(), "{taken:?}");
    }
    for bytes in founder.people.key_slots.clone() {
        let hash = KeySlotHash(sha256(&bytes));
        let taken = store.add_key_slot(SealedKeySlot { hash, bytes });
        assert!(taken.is_ok(), "{taken:?}");
    }
}

/// A window of Ana's on the document `document`, whose [`founder`] she is.
pub(crate) async fn window<S: Store + Send + 'static>(
    documents: &Documents<S>,
    document: DocumentId,
) -> Result<AttachedWindow, Error>
where
    S::Error: Send + Sync + 'static,
{
    documents.open_as(document, "Ana", PASSWORD).await
}
