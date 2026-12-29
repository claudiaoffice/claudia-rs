//! What the people of a document say of it beside who they are (D3277): its cover, and the devices they use.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{People, PeopleChange, PeopleRecord, PublicKey, Role};
use crate::replication::AuthorId;
use crate::storage::PeopleRecordId;

/// Which app a document belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DocumentApp {
    /// A text.
    Composes,
    /// A calculation.
    Computes,
    /// Slides.
    Creates,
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
    /// The one counts that no other knew; of several, that with the lowest id. The title, the app and the time are the owner's to
    /// set: of anybody else's cover only the rest counts.
    #[must_use]
    pub fn cover(&self, records: &BTreeMap<PeopleRecordId, PeopleRecord>) -> Option<Cover> {
        let set_by = |may: fn(Role) -> bool| {
            let by_them = records.iter().filter_map(move |(&id, record)| match &record.change {
                PeopleChange::CoverSet(cover) if self.signer(&record.signer).is_some_and(|(_, role)| may(role)) => {
                    Some((id, cover))
                }
                _ => None,
            });
            last_set(records, by_them.collect())
        };
        let owners = set_by(|role| role == Role::Owner)?;
        let latest = set_by(|role| role != Role::Viewer).unwrap_or(owners);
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
        for record in records.values() {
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

    /// The confirmed user who signs with `key`, and what they may do.
    fn signer(&self, key: &PublicKey) -> Option<(AuthorId, Role)> {
        let mut users = self.users().filter(|(_, user)| user.confirmed);
        users
            .find(|(_, user)| user.keys.signing == *key)
            .map(|(id, user)| (id, user.role))
    }
}

/// The one of `covers` that no other knew, by what each of `records` builds on; of several, that with the lowest id.
fn last_set<'a>(
    records: &BTreeMap<PeopleRecordId, PeopleRecord>,
    mut covers: BTreeMap<PeopleRecordId, &'a Cover>,
) -> Option<&'a Cover> {
    let mut known = BTreeSet::new();
    let mut next: Vec<_> = covers
        .keys()
        .filter_map(|id| records.get(id))
        .flat_map(|record| &record.knew)
        .collect();
    while let Some(id) = next.pop() {
        if known.insert(*id) {
            next.extend(records.get(id).into_iter().flat_map(|record| &record.knew));
        }
    }
    covers.retain(|id, _| !known.contains(id));
    covers.into_values().next()
}
