//! What the people of a document say of it beside who they are (D3277): its cover, and the devices they use.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::list::Known;
use super::{People, PeopleChange, PeopleRecord, PublicKey, Role};
use crate::replication::AuthorId;
use crate::storage::PeopleRecordId;

/// Which app a document belongs to: one byte, in its cover and in an offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "u8", into = "u8")]
pub enum DocumentApp {
    /// A text.
    Composes,
    /// A calculation.
    Computes,
    /// Slides.
    Creates,
    /// An app this version does not know, by its byte: whoever sets the cover anew writes the same.
    Unknown(u8),
}

impl From<u8> for DocumentApp {
    fn from(byte: u8) -> Self {
        match byte {
            1 => Self::Composes,
            2 => Self::Computes,
            3 => Self::Creates,
            other => Self::Unknown(other),
        }
    }
}

impl From<DocumentApp> for u8 {
    fn from(app: DocumentApp) -> Self {
        match app {
            DocumentApp::Composes => 1,
            DocumentApp::Computes => 2,
            DocumentApp::Creates => 3,
            DocumentApp::Unknown(byte) => byte,
        }
    }
}

/// What a document says of itself to everybody who finds its file.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cover {
    /// What it is called; empty when it has no name.
    pub title: String,
    /// What it is about.
    pub description: String,
    /// Words to find it by.
    pub keywords: Vec<String>,
    /// Which app opens it.
    pub app: DocumentApp,
    /// When it was created, in whole seconds since 1970.
    pub created: u64,
}

impl std::fmt::Debug for Cover {
    /// Leaves the words out, so that they reach no log (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cover")
            .field("app", &self.app)
            .field("created", &self.created)
            .finish_non_exhaustive()
    }
}

/// How many devices of one user count: whoever begins an epoch seals its access key for each.
pub const DEVICES_OF_A_USER: usize = 32;

/// Devices by their ids, each with what it receives keys with.
pub type Devices<'a> = Vec<([u8; 32], &'a PublicKey)>;

impl People {
    /// The document's cover by `records`, which these people were worked out from; `None` when nobody who counts set one.
    ///
    /// The one counts that no other replaces; of several, that with the lowest id. The title, the app and the time are the owner's to
    /// set: of anybody else's cover only the rest counts.
    #[must_use]
    pub fn cover(&self, records: &BTreeMap<PeopleRecordId, PeopleRecord>) -> Option<Cover> {
        let covers = self
            .known(records)
            .into_iter()
            .filter_map(|(id, record)| match &record.change {
                PeopleChange::CoverSet { cover, replaces } => {
                    let (_, role) = self.signer(&record.signer)?;
                    (role != Role::Viewer).then_some((id, (role, cover, replaces)))
                }
                _ => None,
            });
        let covers: Covers<'_> = covers.collect();
        let owners = last_set(&covers, |role| role == Role::Owner)?;
        let latest = last_set(&covers, |_| true).unwrap_or(owners);
        Some(Cover {
            description: latest.description.clone(),
            keywords: latest.keywords.clone(),
            ..owners.clone()
        })
    }

    /// The devices each confirmed user named by `records`, and what each receives keys with: of more than
    /// [`DEVICES_OF_A_USER`], those whose records have the lowest ids.
    #[must_use]
    pub fn devices<'a>(&self, records: &'a BTreeMap<PeopleRecordId, PeopleRecord>) -> BTreeMap<AuthorId, Devices<'a>> {
        let mut devices: BTreeMap<AuthorId, Devices<'a>> = BTreeMap::new();
        for record in self.known(records).into_values() {
            let PeopleChange::DeviceNamed { device, receiving } = &record.change else {
                continue;
            };
            let Some((user, _)) = self.signer(&record.signer) else {
                continue;
            };
            let theirs = devices.entry(user).or_default();
            if theirs.len() < DEVICES_OF_A_USER && !theirs.contains(&(*device, receiving)) {
                theirs.push((*device, receiving));
            }
        }
        devices
    }

    /// Those of `records` that lack none they build on: the same on every device that has them.
    fn known<'a>(
        &self,
        records: &'a BTreeMap<PeopleRecordId, PeopleRecord>,
    ) -> BTreeMap<PeopleRecordId, &'a PeopleRecord> {
        let first = self.first_record();
        let founding = records.get(&first);
        founding.map_or_default(|founding| Known::from(first, founding, records).records)
    }

    /// The confirmed user who signs with `key`, and what they may do.
    fn signer(&self, key: &PublicKey) -> Option<(AuthorId, Role)> {
        let mut users = self.users().filter(|(_, user)| user.confirmed);
        users
            .find(|(_, user)| user.keys.signing == *key)
            .map(|(id, user)| (id, user.role))
    }
}

/// The covers set by those who may edit, each with its maker's role and what it replaces.
type Covers<'a> = BTreeMap<PeopleRecordId, (Role, &'a Cover, &'a BTreeSet<PeopleRecordId>)>;

/// Of the covers by those who `may` set what is asked for, the one that no other of them replaces, directly or not; of several, that with
/// the lowest id.
fn last_set<'a>(covers: &Covers<'a>, may: fn(Role) -> bool) -> Option<&'a Cover> {
    let theirs = || covers.iter().filter(|(_, (role, ..))| may(*role));
    let mut replaced = BTreeSet::new();
    let mut next: Vec<_> = theirs().flat_map(|(_, (.., replaces))| *replaces).collect();
    while let Some(id) = next.pop() {
        if replaced.insert(*id) {
            next.extend(covers.get(id).into_iter().flat_map(|(.., replaces)| *replaces));
        }
    }
    let (_, (_, cover, _)) = theirs().find(|(id, _)| !replaced.contains(id))?;
    Some(cover)
}
