//! What `claudia` uses when the command line does not say (D3096): the system's place for a program's data, the working
//! folder in the person's documents (D3222), and the web build of the checkout the program was built from.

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
    let folder = |name| variable(name).map(PathBuf::from).filter(|folder| folder.is_absolute());
    let data = match system {
        System::Windows => folder("APPDATA"),
        System::MacOs => folder("HOME").map(|home| home.join("Library").join("Application Support")),
        System::Other => folder("XDG_DATA_HOME").or_else(|| folder("HOME").map(|home| home.join(".local/share"))),
    };
    data.map(|data| data.join("claudia"))
}

/// The usual working folder: `Claudia` in the folder the system calls the person's documents, such as `Dokumente` on a
/// German Linux, or in `Documents` in their home folder where the system names none; `None` when it has no home folder
/// for them either.
pub(super) fn working_folder() -> Option<PathBuf> {
    dirs::document_dir()
        .or_else(|| dirs::home_dir().map(|home| home.join("Documents")))
        .map(|documents| documents.join(super::data_folder::WORKING))
}

/// The web build of the checkout this program was built from; `None` when it is not built, or the checkout is gone.
#[must_use]
pub fn web_build() -> Option<PathBuf> {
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

    /// Where an absolute path starts on the system the tests run on.
    const ROOT: &str = if cfg!(windows) { "C:/" } else { "/" };

    /// The path `inside` the root, absolute on the system the tests run on.
    fn absolute(inside: &str) -> String {
        format!("{ROOT}{inside}")
    }

    /// The data folder on `system` with the environment `variables`.
    fn on(system: System, variables: &[(&str, String)]) -> Option<PathBuf> {
        data_folder_on(system, |name| {
            let (_, value) = variables.iter().find(|(known, _)| *known == name)?;
            Some(value.clone().into())
        })
    }

    #[test]
    fn each_system_has_its_own_place_for_the_data() {
        let home = || ("HOME", absolute("home/ana"));
        assert_eq!(
            on(System::Other, &[home()]),
            Some(absolute("home/ana/.local/share/claudia").into())
        );
        assert_eq!(
            on(System::Other, &[home(), ("XDG_DATA_HOME", absolute("data"))]),
            Some(absolute("data/claudia").into())
        );
        assert_eq!(
            on(System::MacOs, &[home()]),
            Some(absolute("home/ana/Library/Application Support/claudia").into())
        );
        assert_eq!(
            on(System::Windows, &[home(), ("APPDATA", absolute("ana/roaming"))]),
            Some(absolute("ana/roaming/claudia").into())
        );
    }

    #[test]
    fn this_system_has_a_place_of_its_own_for_claudia() {
        let folder = data_folder().unwrap();
        assert!(folder.is_absolute() && folder.ends_with("claudia"), "{folder:?}");
    }

    #[test]
    fn the_usual_working_folder_is_claudia_in_the_persons_documents() {
        let folder = working_folder().unwrap();
        assert!(folder.is_absolute() && folder.ends_with("Claudia"), "{folder:?}");
        assert!(folder.parent().unwrap().file_name().is_some(), "{folder:?}");
    }

    #[test]
    fn a_place_that_is_missing_or_not_absolute_is_not_taken() {
        assert_eq!(on(System::Windows, &[("HOME", absolute("home/ana"))]), None);
        assert_eq!(on(System::MacOs, &[]), None);
        assert_eq!(on(System::Other, &[("HOME", String::new())]), None);
        assert_eq!(
            on(
                System::Other,
                &[("HOME", absolute("home/ana")), ("XDG_DATA_HOME", "data".to_owned())]
            ),
            Some(absolute("home/ana/.local/share/claudia").into())
        );
    }

    #[test]
    fn the_checkouts_web_build_is_taken_only_with_its_page() {
        assert!(web_build().is_none_or(|folder| folder.join("index.html").is_file()));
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
