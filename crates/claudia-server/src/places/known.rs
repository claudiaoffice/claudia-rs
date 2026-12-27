//! The places this device knows, kept in `<data>/places.toml` (D3212): the devices whose person, or whose document, was
//! accepted once.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use claudia_encrypt::DeviceId;
use serde::{Deserialize, Serialize};

use super::DeviceAddress;
use super::hex::{of_hex, to_hex};
use super::names::shown_name;
use crate::Error;
use crate::program::versioned;

/// The file's name in the data folder.
const FILE: &str = "places.toml";

/// A device this one knows.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct KnownPlace {
    /// What the device calls itself. Never logged (coding standards §6).
    pub(super) name: String,
    /// Where it is reached; `None` when it can't be, and connects by itself.
    pub(super) address: Option<DeviceAddress>,
}

/// The places known, and the file they are kept in.
pub(super) struct KnownPlaces {
    file: PathBuf,
    places: BTreeMap<DeviceId, KnownPlace>,
}

/// What `places.toml` holds.
#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct PlacesFile {
    places: Vec<PlaceEntry>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlaceEntry {
    /// The device's id, in hexadecimal.
    device: String,
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    address: Option<String>,
}

impl PlaceEntry {
    /// The place, unless the entry names no device or no address.
    fn read(&self) -> Option<(DeviceId, KnownPlace)> {
        let address = match &self.address {
            Some(address) => Some(DeviceAddress::typed(address)?),
            None => None,
        };
        let name = shown_name(&self.name);
        Some((DeviceId(of_hex(&self.device)?), KnownPlace { name, address }))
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
                reason: "a place in it has no device id, or an address that is none".into(),
            });
        };
        Ok(Self { file, places })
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

    /// Forgets `device`.
    pub(super) fn forget(&mut self, device: DeviceId) {
        if self.places.remove(&device).is_some() {
            self.write();
        }
    }

    fn write(&self) {
        let places = self.places.iter().map(|(device, place)| PlaceEntry {
            device: to_hex(&device.0),
            name: place.name.clone(),
            address: place.address.as_ref().map(DeviceAddress::shown),
        });
        let kept = PlacesFile {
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

    #[test]
    fn a_file_with_a_place_that_is_none_is_refused() {
        let data = folder("refused");
        for entry in [
            "device = \"12\"\nname = \"Ben\"",
            &format!("device = \"{}\"\nname = \"Ben\"\naddress = \"a b\"", "00".repeat(32)),
        ] {
            std::fs::write(data.join(FILE), format!("format = 1\n[[places]]\n{entry}\n")).unwrap();
            assert!(
                matches!(KnownPlaces::load(&data), Err(Error::Corrupt { .. })),
                "{entry}"
            );
        }
        std::fs::remove_dir_all(&data).unwrap();
    }

    /// The person accepted: a full disk must not undo it.
    #[test]
    fn a_place_is_known_also_when_the_file_cannot_be_written() {
        let data = folder("unwritable");
        std::fs::create_dir_all(data.join("places.toml.tmp")).unwrap();
        let mut known = KnownPlaces::load(&data).unwrap();
        let (name, address) = ("Ben's laptop".into(), None);
        known.keep(DeviceId([1; 32]), KnownPlace { name, address });
        std::fs::remove_dir_all(&data).unwrap();
        assert!(known.has(DeviceId([1; 32])));
    }
}
