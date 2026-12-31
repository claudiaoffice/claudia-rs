//! The places this device knows, kept in `<data>/places.toml` (D3212): the devices whose person, or whose document, was
//! accepted once, what this person calls them, and the documents both have (D3215).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use claudia_encrypt::DeviceId;
use serde::{Deserialize, Serialize};

use super::DeviceAddress;
use super::hex::{of_hex, to_hex};
use super::names::shown_name;
use crate::Error;
use crate::program::{DocumentId, is_of_an_older_version, versioned};

/// The file's name in the data folder.
const FILE: &str = "places.toml";

/// A device this one knows.
#[derive(Clone, Default, PartialEq, Eq)]
pub(super) struct KnownPlace {
    /// What the device calls itself. Never logged (coding standards §6).
    pub(super) name: String,
    /// What this person calls it, if they gave it a name of their own. Never logged, and told to nobody.
    pub(super) called: Option<String>,
    /// Where it is reached; `None` when it can't be, and connects by itself.
    pub(super) address: Option<DeviceAddress>,
    /// The documents both had when the device last told.
    pub(super) documents: BTreeSet<DocumentId>,
    /// The documents it had too at some time and that are not among `documents` any more, as when it deleted them: removing the
    /// place ends the wait for them as well (D3218).
    pub(super) had: BTreeSet<DocumentId>,
}

impl KnownPlace {
    /// The documents both have are `common` now.
    pub(super) fn has_in_common(&mut self, common: &BTreeSet<DocumentId>) {
        self.had.append(&mut self.documents);
        self.had.retain(|document| !common.contains(document));
        self.documents.clone_from(common);
    }

    /// What the pages call it.
    pub(super) fn shown_name(&self) -> &str {
        self.called.as_ref().unwrap_or(&self.name)
    }
}

/// The places known, and the file they are kept in.
pub(super) struct KnownPlaces {
    file: PathBuf,
    places: BTreeMap<DeviceId, KnownPlace>,
    /// The documents whose last place was removed, until each document host was told (D3218).
    without_place: BTreeSet<DocumentId>,
    /// Whether another device told something that is not on the disk yet.
    unwritten: bool,
}

/// What `places.toml` holds.
#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct PlacesFile {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    without_place: Vec<String>,
    places: Vec<PlaceEntry>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlaceEntry {
    /// The device's id, in hexadecimal.
    device: String,
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    called: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    address: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    documents: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    had: Vec<String>,
}

/// The documents whose ids are `texts`; `None` when one is no id. Those of documents that don't open any more are passed over.
fn documents(texts: &[String]) -> Option<BTreeSet<DocumentId>> {
    let still_open = texts.iter().filter(|text| !is_of_an_older_version(text));
    still_open.map(|text| text.parse().ok()).collect()
}

impl PlaceEntry {
    /// The place, unless the entry names no device, or an address or a document that is none.
    fn read(&self) -> Option<(DeviceId, KnownPlace)> {
        let address = match &self.address {
            Some(address) => Some(DeviceAddress::typed(address)?),
            None => None,
        };
        let called = self
            .called
            .as_deref()
            .map(shown_name)
            .filter(|called| !called.is_empty());
        let place = KnownPlace {
            name: shown_name(&self.name),
            called,
            address,
            documents: documents(&self.documents)?,
            had: documents(&self.had)?,
        };
        Some((DeviceId(of_hex(&self.device)?), place))
    }
}

impl KnownPlaces {
    /// The places kept in the data folder `data`.
    ///
    /// # Errors
    ///
    /// When the file cannot be read, is of a newer format, or is not what this program writes.
    pub(super) fn load(data: &Path) -> Result<Self, Error> {
        let file = data.join(FILE);
        let kept = versioned::read::<PlacesFile>(&file)?.unwrap_or_default();
        let places: Option<_> = kept.places.iter().map(PlaceEntry::read).collect();
        let Some(places) = places else {
            return Err(Error::Corrupt {
                path: file,
                reason: "a place in it has no device id, or an address or a document that is none".into(),
            });
        };
        let Some(without_place) = documents(&kept.without_place) else {
            return Err(Error::Corrupt {
                path: file,
                reason: "a document without a place in it is none".into(),
            });
        };
        Ok(Self {
            file,
            places,
            without_place,
            unwritten: false,
        })
    }

    pub(super) fn get(&self, device: DeviceId) -> Option<&KnownPlace> {
        self.places.get(&device)
    }

    pub(super) fn has(&self, device: DeviceId) -> bool {
        self.places.contains_key(&device)
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = (DeviceId, &KnownPlace)> {
        self.places.iter().map(|(&device, place)| (device, place))
    }

    /// Knows `device` as `place` from now on. Kept in memory also when the file cannot be written, which the log says: the
    /// person accepted it, and it lasts until claudia stops.
    pub(super) fn keep(&mut self, device: DeviceId, place: KnownPlace) {
        if self.places.get(&device) == Some(&place) {
            return;
        }
        self.places.insert(device, place);
        self.write();
    }

    /// Changes what is known of `device`, if it is a place.
    pub(super) fn change(&mut self, device: DeviceId, change: impl FnOnce(&mut KnownPlace)) {
        if let Some(mut place) = self.places.get(&device).cloned() {
            change(&mut place);
            self.keep(device, place);
        }
    }

    /// Changes what is known of `device`, if it is a place, by what that device told: written [later](Self::write_told), as
    /// another device can tell something new without end.
    pub(super) fn told(&mut self, device: DeviceId, change: impl FnOnce(&mut KnownPlace)) {
        if let Some(place) = self.places.get_mut(&device) {
            let before = place.clone();
            change(place);
            self.unwritten |= *place != before;
        }
    }

    /// Whether something told waits to be written.
    pub(super) fn is_unwritten(&self) -> bool {
        self.unwritten
    }

    /// Writes what other devices told since the last time.
    pub(super) fn write_told(&mut self) {
        if self.unwritten {
            self.write();
        }
    }

    /// `device`, which calls itself `name`, is a place, reached at `address`: a new one, or one known, whose own name and
    /// documents stay.
    pub(super) fn meet(&mut self, device: DeviceId, name: String, address: Option<DeviceAddress>) {
        let known = self.places.get(&device).cloned().unwrap_or_default();
        self.keep(device, KnownPlace { name, address, ..known });
    }

    /// Forgets `device`.
    pub(super) fn forget(&mut self, device: DeviceId) {
        self.remove(device, []);
    }

    /// Forgets `device`, which was the last place that has `documents`: kept with it in one write, so that a crash loses neither.
    pub(super) fn remove(&mut self, device: DeviceId, documents: impl IntoIterator<Item = DocumentId>) {
        if self.places.remove(&device).is_some() {
            self.without_place.extend(documents);
            self.write();
        }
    }

    /// The documents whose last place was removed, and whose document hosts are still to be told.
    pub(super) fn without_place(&self) -> &BTreeSet<DocumentId> {
        &self.without_place
    }

    /// The document host of `document` was told, or a place has it again.
    pub(super) fn told_without_place(&mut self, document: DocumentId) {
        if self.without_place.remove(&document) {
            self.write();
        }
    }

    fn write(&mut self) {
        self.unwritten = false;
        let places = self.places.iter().map(|(device, place)| PlaceEntry {
            device: to_hex(&device.0),
            name: place.name.clone(),
            called: place.called.clone(),
            documents: place.documents.iter().map(ToString::to_string).collect(),
            had: place.had.iter().map(ToString::to_string).collect(),
            address: place.address.as_ref().map(DeviceAddress::shown),
        });
        let kept = PlacesFile {
            without_place: self.without_place.iter().map(ToString::to_string).collect(),
            places: places.collect(),
        };
        if let Err(error) = versioned::write_private(&self.file, &kept) {
            tracing::error!(%error, "the places could not be written; what changed holds until claudia stops");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("claudia-server-known-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn the_places_are_there_after_a_restart() {
        let data = folder("restart");
        let place = |name: &str, address: Option<&str>| KnownPlace {
            name: name.into(),
            address: address.and_then(DeviceAddress::typed),
            ..KnownPlace::default()
        };
        let mut known = KnownPlaces::load(&data).unwrap();
        assert_eq!(known.iter().count(), 0);
        known.keep(DeviceId([1; 32]), place("Ben's laptop", Some("192.168.1.23")));
        known.keep(DeviceId([2; 32]), place("Studio PC", None));
        known.keep(DeviceId([1; 32]), place("Ben's laptop", Some("192.168.1.24:9000")));
        let again = KnownPlaces::load(&data).unwrap();
        assert!(again.places == known.places);
        assert_eq!(again.iter().count(), 2);
        known.forget(DeviceId([2; 32]));
        let again = KnownPlaces::load(&data).unwrap();
        std::fs::remove_dir_all(&data).unwrap();
        assert!(!again.has(DeviceId([2; 32])) && again.has(DeviceId([1; 32])));
    }

    /// What the person calls a place and what both have stay when it is met again; what the device tells is written later.
    #[test]
    fn a_place_met_again_keeps_the_persons_name_and_the_documents() {
        let data = folder("again");
        let ben = DeviceId([1; 32]);
        let thesis: DocumentId = "00000000000000000000000000000a7a-1".parse().unwrap();
        let mut known = KnownPlaces::load(&data).unwrap();
        known.meet(ben, "Ben's laptop".into(), None);
        assert_eq!(known.get(ben).unwrap().shown_name(), "Ben's laptop");
        known.change(ben, |place| place.called = Some("Ben at home".into()));
        known.told(ben, |place| place.documents = [thesis].into());
        assert!(known.is_unwritten());
        let on_disk = KnownPlaces::load(&data).unwrap();
        assert!(on_disk.get(ben).unwrap().documents.is_empty());
        known.write_told();
        assert!(!known.is_unwritten());
        known.told(ben, |place| place.documents = [thesis].into());
        known.told(DeviceId([2; 32]), |place| place.name = "nobody".into());
        assert!(!known.is_unwritten(), "nothing new");
        known.meet(ben, "Ben's desktop".into(), DeviceAddress::typed("192.168.1.23"));
        let mut again = KnownPlaces::load(&data).unwrap();
        std::fs::remove_dir_all(&data).unwrap();
        let place = again.get(ben).unwrap();
        assert_eq!(
            (place.shown_name(), place.name.as_str()),
            ("Ben at home", "Ben's desktop")
        );
        assert_eq!(place.documents, [thesis].into());
        again.change(DeviceId([2; 32]), |_| unreachable!("it is no place"));
    }

    /// After the update that made ids longer: Ana's old documents don't open any more, but her places are to stay.
    #[test]
    fn a_place_stays_whose_documents_an_older_version_made() {
        let data = folder("older");
        let ben = DeviceId([1; 32]);
        let thesis: DocumentId = "00000000000000000000000000000a7a-1".parse().unwrap();
        let file = format!(
            "format = 1\nwithout_place = [\"0000000000000b7b-1\"]\n[[places]]\ndevice = \"{}\"\nname = \"Ben's laptop\"\n\
             documents = [\"0000000000000a7a-1\", \"{thesis}\"]\nhad = [\"0000000000000c7c-1a\"]\n",
            "01".repeat(32)
        );
        std::fs::write(data.join(FILE), file).unwrap();
        let known = KnownPlaces::load(&data).unwrap();
        std::fs::remove_dir_all(&data).unwrap();
        let place = known.get(ben).unwrap();
        assert_eq!((&place.documents, &place.had), (&[thesis].into(), &[].into()));
        assert!(known.without_place.is_empty());
    }

    #[test]
    fn a_file_with_a_place_that_is_none_is_refused() {
        let data = folder("refused");
        for entry in [
            "device = \"12\"\nname = \"Ben\"",
            &format!("device = \"{}\"\nname = \"Ben\"\naddress = \"a b\"", "00".repeat(32)),
            &format!("device = \"{}\"\nname = \"Ben\"\ndocuments = [\"12\"]", "00".repeat(32)),
        ] {
            std::fs::write(data.join(FILE), format!("format = 1\n[[places]]\n{entry}\n")).unwrap();
            assert!(
                matches!(KnownPlaces::load(&data), Err(Error::Corrupt { .. })),
                "{entry}"
            );
        }
        std::fs::write(data.join(FILE), "format = 1\nwithout_place = [\"12\"]\nplaces = []\n").unwrap();
        assert!(matches!(KnownPlaces::load(&data), Err(Error::Corrupt { .. })));
        std::fs::remove_dir_all(&data).unwrap();
    }

    /// The person accepted: a full disk must not undo it.
    #[test]
    fn a_place_is_known_also_when_the_file_cannot_be_written() {
        let data = folder("unwritable");
        std::fs::create_dir_all(data.join("places.toml.tmp")).unwrap();
        let mut known = KnownPlaces::load(&data).unwrap();
        known.meet(DeviceId([1; 32]), "Ben's laptop".into(), None);
        std::fs::remove_dir_all(&data).unwrap();
        assert!(known.has(DeviceId([1; 32])));
    }
}
