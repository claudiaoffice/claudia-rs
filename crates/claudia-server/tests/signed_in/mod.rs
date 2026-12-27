//! How the tests get past signing in without a hello (E18.14): a document host unlocked for somebody, and documents that have
//! a first user with a password. The tests inside the crate use this file too.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use claudia_core::people::{People, PeopleChange, PeopleRecord, PublicKey, PublicKeys};
use claudia_core::replication::{AuthorId, Dot, OpeningId};
use claudia_core::storage::{KeySlotHash, MemoryStore, PeopleRecordId, SealedKeySlot, SealedPeopleRecord, Store};
use claudia_encrypt::{PasswordCost, sha256};
use claudia_server::Error;
use claudia_server::documents::Documents;
use claudia_server::host::{AttachedWindow, DocumentHost, HostNow, HostOutput};
use claudia_server::program::{DocumentFolder, DocumentId, Settings};
use claudia_server::sign_in::Founder;

/// The password of every user of the tests.
pub(crate) const PASSWORD: &str = "Thesis-2027";

/// Each test file that shares this uses a part of it: the rest is named here, so that it doesn't count as dead.
const _: () = {
    let _ = (author_called, only, founder, founding_author, PASSWORD);
    let _ = add_people::<MemoryStore>;
    let _ = window::<MemoryStore>;
    let _ = open_host::<MemoryStore, fn(&DocumentFolder) -> Result<MemoryStore, Error>>;
};

/// The author id of who is called `name`, where no key makes it.
pub(crate) fn author_called(name: &str) -> AuthorId {
    let hash = sha256(name.as_bytes());
    AuthorId(hash.iter().take(4).fold(1, |id, &byte| id << 8 | u64::from(byte)))
}

/// The people of a document whose one user is called `name`.
pub(crate) fn only(name: &str) -> People {
    let key = PublicKey(name.as_bytes().to_vec());
    let first = PeopleRecordId([1; 32]);
    let change = PeopleChange::Founded {
        document: Dot {
            opening: OpeningId::from_random(1),
            counter: 1,
        },
        user: author_called(name),
        name: name.to_owned(),
        keys: PublicKeys {
            signing: key.clone(),
            receiving: key.clone(),
        },
    };
    let record = PeopleRecord {
        signer: key,
        knew: [].into(),
        change,
    };
    People::of(first, &BTreeMap::from([(first, record)])).unwrap_or_else(|| unreachable!("the record makes an owner"))
}

/// Opens a document host as the program does, and unlocks it at once for its only user, called `name`: with it, what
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
    let made = host.unlock(author_called(name), only(name), now)?;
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
    for bytes in founder.people.records.clone() {
        let id = PeopleRecordId(sha256(&bytes));
        let taken = store.add_people_record(SealedPeopleRecord { id, bytes });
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
