//! What `claudia` uses when the command line does not say (D3096): the system's place for a program's data, and the
//! web build of the checkout the program was built from.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The checkout's web build, as `npm run build` in `web/` writes it; from this crate's folder.
const WEB_BUILD: &str = "../../web/.output/public";

/// The systems whose places for a program's data differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum System {
    Windows,
    MacOs,
    /// Linux and every other: the XDG base directories.
    Other,
}

impl System {
    /// The one this program was built for.
    const fn here() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else {
            Self::Other
        }
    }
}

/// The system's folder for claudia's data; `None` when the environment does not say where the person's folders are.
pub(super) fn data_folder() -> Option<PathBuf> {
    data_folder_on(System::here(), |name| std::env::var_os(name))
}

/// The folder for claudia's data on `system`, whose environment `variable` reads. A place that is not absolute is
/// passed over, as the XDG specification asks, so that the data never depends on where claudia was started.
fn data_folder_on(system: System, variable: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let folder = |name| variable(name).map(PathBuf::from).filter(|folder| folder.has_root());
    let data = match system {
        System::Windows => folder("APPDATA"),
        System::MacOs => folder("HOME").map(|home| home.join("Library").join("Application Support")),
        System::Other => folder("XDG_DATA_HOME").or_else(|| folder("HOME").map(|home| home.join(".local/share"))),
    };
    data.map(|data| data.join("claudia"))
}

/// The web build of the checkout this program was built from; `None` when it is not built, or the checkout is gone.
pub(super) fn web_build() -> Option<PathBuf> {
    web_build_in(&Path::new(env!("CARGO_MANIFEST_DIR")).join(WEB_BUILD))
}

/// `folder`, if it holds a web build: its page.
fn web_build_in(folder: &Path) -> Option<PathBuf> {
    let folder = folder.canonicalize().ok()?;
    folder.join("index.html").is_file().then_some(folder)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The data folder on `system` with the environment `variables`.
    fn on(system: System, variables: &[(&str, &str)]) -> Option<PathBuf> {
        data_folder_on(system, |name| {
            let (_, value) = variables.iter().find(|(known, _)| *known == name)?;
            Some(value.into())
        })
    }

    #[test]
    fn each_system_has_its_own_place_for_the_data() {
        let home = ("HOME", "/home/ana");
        assert_eq!(
            on(System::Other, &[home]),
            Some("/home/ana/.local/share/claudia".into())
        );
        assert_eq!(
            on(System::Other, &[home, ("XDG_DATA_HOME", "/data")]),
            Some("/data/claudia".into())
        );
        assert_eq!(
            on(System::MacOs, &[home]),
            Some("/home/ana/Library/Application Support/claudia".into())
        );
        assert_eq!(
            on(System::Windows, &[home, ("APPDATA", "/ana/roaming")]),
            Some("/ana/roaming/claudia".into())
        );
    }

    #[test]
    fn a_place_that_is_missing_or_not_absolute_is_not_taken() {
        assert_eq!(on(System::Windows, &[("HOME", "/home/ana")]), None);
        assert_eq!(on(System::MacOs, &[]), None);
        assert_eq!(on(System::Other, &[("HOME", "")]), None);
        assert_eq!(
            on(System::Other, &[("HOME", "/home/ana"), ("XDG_DATA_HOME", "data")]),
            Some("/home/ana/.local/share/claudia".into())
        );
    }

    #[test]
    fn a_folder_without_a_page_is_no_web_build() {
        let folder = std::env::temp_dir().join(format!("claudia-server-web-build-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let empty = web_build_in(&folder);
        std::fs::write(folder.join("index.html"), "<p>claudia</p>").unwrap();
        let built = web_build_in(&folder);
        let _ = std::fs::remove_dir_all(&folder);
        assert_eq!(empty, None);
        assert_eq!(built.unwrap().file_name(), folder.file_name());
        assert_eq!(web_build_in(&folder), None);
    }
}
