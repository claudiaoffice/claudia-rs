//! This device (D3200, D3212): its lasting key, from which its id comes, and its name, kept in `<data>/device.toml`,
//! which only its owner can read.

use std::path::Path;

use claudia_encrypt::{DeviceId, DeviceKey, PRIVATE_KEY};
use serde::{Deserialize, Serialize};

use super::names::shown_name;
use crate::Error;
use crate::program::versioned;

/// The file's name in the data folder.
const FILE: &str = "device.toml";

/// What a device is called whose computer has no name of its own.
const NAMELESS: &str = "claudia";

/// This device, as others know it.
#[derive(Clone, PartialEq, Eq)]
pub struct ThisDevice {
    /// Its id, which stays the same.
    pub id: DeviceId,
    /// What it calls itself. Never logged (coding standards §6).
    pub name: String,
}

impl std::fmt::Debug for ThisDevice {
    /// Leaves the name out, so that it reaches no log (coding standards §6).
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ThisDevice")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// What `device.toml` holds.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DeviceFile {
    /// The private key, in hexadecimal.
    key: String,
    name: String,
}

impl ThisDevice {
    /// The device whose data folder is `data`, and its key: drawn, and its name taken from the computer's, at the first start.
    ///
    /// # Errors
    ///
    /// When the file cannot be read or written, is of a newer format, or holds no key: a new one is never drawn in its
    /// place, as every other device knows this one by it. When the system gives no random numbers.
    pub(crate) fn load(data: &Path) -> Result<(Self, DeviceKey), Error> {
        Self::load_named(data, computers_name)
    }

    fn load_named(data: &Path, name: impl FnOnce() -> String) -> Result<(Self, DeviceKey), Error> {
        let path = data.join(FILE);
        if let Some(kept) = versioned::read::<DeviceFile>(&path)? {
            // One copied or restored with other rights is closed again.
            close_to_others(&path)?;
            let key = private_key(&kept.key).and_then(|key| DeviceKey::of_private(&key).ok());
            let key = key.ok_or_else(|| Error::Corrupt {
                path,
                reason: "it holds no key of a device".into(),
            })?;
            let this = Self {
                id: key.id(),
                name: shown_name(&kept.name),
            };
            return Ok((this, key));
        }
        let key = DeviceKey::draw().map_err(Error::Cryptography)?;
        let name = name();
        let private = key.private().map_err(Error::Cryptography)?;
        let kept = DeviceFile {
            key: super::hex::to_hex(&private[..]),
            name: name.clone(),
        };
        versioned::write_private(&path, &kept)?;
        Ok((Self { id: key.id(), name }, key))
    }

    /// Calls the device `name` from now on, also after a restart: its file, in the data folder `data`, keeps its key.
    ///
    /// # Errors
    ///
    /// When the file cannot be read or written; the name holds until the program stops all the same.
    pub(super) fn rename(&mut self, data: &Path, name: String) -> Result<(), Error> {
        self.name.clone_from(&name);
        let path = data.join(FILE);
        let kept = versioned::read::<DeviceFile>(&path)?.ok_or_else(|| Error::Corrupt {
            path: path.clone(),
            reason: "it is gone".into(),
        })?;
        versioned::write_private(&path, &DeviceFile { name, ..kept })
    }
}

/// The private key `digits` writes in hexadecimal.
fn private_key(digits: &str) -> Option<[u8; PRIVATE_KEY]> {
    super::hex::of_hex(digits)
}

/// What the person calls their computer.
fn computers_name() -> String {
    name_or_nameless(&whoami::devicename().or_else(|_| whoami::hostname()).unwrap_or_default())
}

/// `name` as it is shown, and what a computer without one is called.
fn name_or_nameless(name: &str) -> String {
    match shown_name(name) {
        name if name.is_empty() => NAMELESS.to_owned(),
        name => name,
    }
}

/// Reading and writing, for a file's owner alone.
#[cfg(unix)]
const ONLY_THE_OWNER: u32 = 0o600;

/// Lets only its owner read the file at `path`.
#[cfg(unix)]
fn close_to_others(path: &Path) -> Result<(), Error> {
    use std::os::unix::fs::PermissionsExt;

    use crate::error::io_error;

    let rights = std::fs::metadata(path).map_err(io_error(path))?.permissions();
    // Compared with the bits that say what kind of file it is left out.
    if rights.mode() & 0o777 == ONLY_THE_OWNER {
        return Ok(());
    }
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(ONLY_THE_OWNER)).map_err(io_error(path))
}

/// Lets only its owner read the file at `path`: on Windows, the folders of a person are closed to others already.
#[cfg(not(unix))]
#[expect(
    clippy::unnecessary_wraps,
    reason = "the same signature as on Unix, where it can fail"
)]
fn close_to_others(_path: &Path) -> Result<(), Error> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("claudia-server-device-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// Must not break: E18.14. The key risk of a device's id: it changes, and no place knows the device any more.
    #[test]
    fn must_not_break_a_device_keeps_its_id_and_name() {
        let data = folder("keeps");
        let first = ThisDevice::load_named(&data, || "Ana's laptop".into()).unwrap();
        let again = ThisDevice::load_named(&data, || "renamed meanwhile".into()).unwrap();
        std::fs::remove_dir_all(&data).unwrap();
        assert_eq!((&again.0, again.1.id()), (&first.0, first.0.id));
        assert_eq!(first.0.name, "Ana's laptop");
    }

    #[test]
    fn a_file_without_a_key_is_refused_and_left() {
        let data = folder("no-key");
        for text in [
            "format = 1\nkey = \"12\"\nname = \"Ana\"\n",
            &format!("format = 1\nkey = \"{}\"\nname = \"Ana\"\n", "00".repeat(PRIVATE_KEY)),
        ] {
            std::fs::write(data.join(FILE), text).unwrap();
            let refused = ThisDevice::load(&data);
            assert!(matches!(refused, Err(Error::Corrupt { .. })), "{refused:?}");
            assert_eq!(std::fs::read_to_string(data.join(FILE)).unwrap(), text);
        }
        std::fs::remove_dir_all(&data).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn only_its_owner_can_read_the_key() {
        use std::os::unix::fs::PermissionsExt;
        let data = folder("private");
        let rights = || std::fs::metadata(data.join(FILE)).unwrap().permissions().mode() & 0o777;
        // Left by a crash, readable by all.
        std::fs::write(data.join("device.toml.tmp"), "").unwrap();
        ThisDevice::load(&data).unwrap();
        assert_eq!(rights(), 0o600);
        std::fs::set_permissions(data.join(FILE), std::fs::Permissions::from_mode(0o644)).unwrap();
        ThisDevice::load(&data).unwrap();
        assert_eq!(rights(), 0o600);
        std::fs::remove_dir_all(&data).unwrap();
    }

    #[test]
    fn the_name_is_not_in_what_debug_prints() {
        let device = ThisDevice {
            id: DeviceId([1; 32]),
            name: "Ana's laptop".into(),
        };
        let printed = format!("{device:?}");
        assert!(printed.contains("ThisDevice") && !printed.contains("Ana"), "{printed}");
    }

    #[test]
    fn a_computer_without_a_name_is_called_something() {
        assert_eq!(name_or_nameless("Ana's laptop"), "Ana's laptop");
        assert_eq!(name_or_nameless(" "), NAMELESS);
        assert_ne!(computers_name(), "");
    }
}
