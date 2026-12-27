//! The settings file, `<data>/settings.toml` (D3085): the lock times and the radius of a lock (D3028, D3069), the
//! author's name, the working folder (D3222), and whether other devices reach this one (D3212), with the caps on their
//! connections (D3186). Written with the defaults when it is missing; a value left out takes its default.

use std::path::{Path, PathBuf};

use claudia_core::replication::LockTimes;
use serde::{Deserialize, Serialize};

use super::versioned;
use crate::Error;
use crate::connection::ListenerCaps;

/// The settings file's name in the data folder.
const FILE: &str = "settings.toml";

/// The program's settings, as the settings file gives them.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    /// The name of the person who writes on this device, shown to the others in presence; empty when they have
    /// given none. Never logged (coding standards §6).
    author_name: String,
    /// Where the documents are, each as one claudia file; empty for the usual place (D3222).
    working_folder: PathBuf,
    /// Whether other devices on the network reach this one (D3212).
    listen: bool,
    locks: Locks,
    listener_for_devices: CapsSetting,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            author_name: String::new(),
            working_folder: PathBuf::new(),
            listen: true,
            locks: Locks::default(),
            listener_for_devices: CapsSetting::default(),
        }
    }
}

/// How locks behave: the times of D3069 in whole seconds, and the radius of D3028.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Locks {
    idle: u64,
    longest: u64,
    pause: u64,
    /// How many words on each side of the cursor a lock takes (D3028; D11 of the predecessor).
    radius: u32,
}

impl Default for Locks {
    fn default() -> Self {
        let LockTimes { idle, longest, pause } = LockTimes::default();
        Self {
            idle,
            longest,
            pause,
            // A first guess, to be set by experiment, as the times are (D3028).
            radius: 5,
        }
    }
}

/// The caps on the listener for devices (D3186), read only when they would let a connection in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "ListenerForDevices", into = "ListenerForDevices")]
struct CapsSetting(ListenerCaps);

/// How many connections the listener for devices holds at once, as the file gives them (D3186).
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct ListenerForDevices {
    /// How many may be open.
    open: usize,
    /// How many of them may still be in their hello.
    in_hello: usize,
}

impl Default for ListenerForDevices {
    fn default() -> Self {
        CapsSetting::default().into()
    }
}

impl From<CapsSetting> for ListenerForDevices {
    fn from(CapsSetting(caps): CapsSetting) -> Self {
        Self {
            open: caps.open(),
            in_hello: caps.in_hello(),
        }
    }
}

impl TryFrom<ListenerForDevices> for CapsSetting {
    type Error = &'static str;

    fn try_from(ListenerForDevices { open, in_hello }: ListenerForDevices) -> Result<Self, Self::Error> {
        ListenerCaps::new(open, in_hello)
            .map(Self)
            .ok_or("the caps on the listener for devices must be above zero, and no more in their hello than open")
    }
}

impl std::fmt::Debug for Settings {
    /// Leaves the author's name out, so that it reaches no log (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Settings")
            .field("listen", &self.listen)
            .field("locks", &self.locks)
            .field("listener_for_devices", &self.listener_for_devices)
            .finish_non_exhaustive()
    }
}

impl Settings {
    /// The settings in the data folder `data`, written there with the defaults when there are none.
    ///
    /// # Errors
    ///
    /// When the file cannot be read or written, is of a newer format, is not what this program writes, names a
    /// setting it does not know, names a working folder by less than its whole path, gives times that cannot work: none zero, and idle no longer than longest; or caps
    /// on the listener for devices that would refuse every connection: either zero, or more in their hello than open.
    pub fn load(data: &Path) -> Result<Self, Error> {
        let path = data.join(FILE);
        let Some(settings) = versioned::read::<Self>(&path)? else {
            let settings = Self::default();
            versioned::write(&path, &settings)?;
            return Ok(settings);
        };
        if !settings.working_folder.as_os_str().is_empty() && !settings.working_folder.is_absolute() {
            return Err(Error::Corrupt {
                path,
                reason: "the working folder must be a whole path, such as /home/ana/Texts or C:\\Texts".into(),
            });
        }
        let Locks {
            idle,
            longest,
            pause,
            radius,
        } = settings.locks;
        if idle == 0 || pause == 0 || radius == 0 || longest < idle {
            return Err(Error::Corrupt {
                path,
                reason: "lock times and radius must be above zero, and idle no longer than longest".into(),
            });
        }
        Ok(settings)
    }

    /// The lock times, for `Replica::set_lock_times` and the document host's timers.
    #[must_use]
    pub fn lock_times(&self) -> LockTimes {
        LockTimes {
            idle: self.locks.idle,
            longest: self.locks.longest,
            pause: self.locks.pause,
        }
    }

    /// Whether other devices on the network reach this one, where the command line does not say.
    #[must_use]
    pub fn listen(&self) -> bool {
        self.listen
    }

    /// The caps on the connections other devices open on the listener for devices (D3186).
    #[must_use]
    pub fn listener_caps(&self) -> ListenerCaps {
        self.listener_for_devices.0
    }

    /// How many words on each side of the cursor a lock takes.
    #[must_use]
    pub fn radius(&self) -> u32 {
        self.locks.radius
    }

    /// The working folder the person set; `None` for the usual place (D3222).
    #[must_use]
    pub fn working_folder(&self) -> Option<&Path> {
        (!self.working_folder.as_os_str().is_empty()).then_some(self.working_folder.as_path())
    }

    /// The author's name, empty when none is given. Never log it (coding standards §6).
    #[must_use]
    pub fn author_name(&self) -> &str {
        &self.author_name
    }

    /// Names the author `name` in place of the name these settings were read with.
    pub(crate) fn name_the_author(&mut self, name: String) {
        self.author_name = name;
    }
}
