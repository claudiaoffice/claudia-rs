//! The program's errors (coding standards §6).

use std::path::{Path, PathBuf};

/// What went wrong when the program started or kept its files.
#[derive(Debug)]
pub enum Error {
    /// The file system failed.
    Io {
        /// The file or folder.
        path: PathBuf,
        /// What the system said.
        source: std::io::Error,
    },
    /// The file was written in a newer format than this version reads. It is left as it is.
    NewerFormat {
        /// The file.
        path: PathBuf,
        /// The format it names.
        found: i64,
    },
    /// The file is not what this program writes.
    Corrupt {
        /// The file.
        path: PathBuf,
        /// What is wrong.
        reason: String,
    },
    /// The system gave no random numbers.
    NoRandomness(getrandom::Error),
    /// The system failed where a key was to be made.
    Cryptography(claudia_encrypt::Error),
    /// No data folder was given, and the system does not say where a program's data goes (D3096).
    NoDataFolder,
    /// Another program holds the data folder (D3084).
    Locked {
        /// The data folder.
        path: PathBuf,
    },
    /// Another program holds the working folder (D3222).
    WorkingFolderLocked {
        /// The working folder.
        path: PathBuf,
    },
    /// A string that is not a document's id in its one form (D3110), which names no other folder: said only where an
    /// id comes in as text.
    NotADocumentId,
    /// The document's file holds another document than the one its folder is named after (D3110).
    OtherDocument,
    /// The document's create did not finish: its file holds no creating step (D3112). Or somebody changed that step, and it did not come
    /// again yet.
    UnfinishedDocument,
    /// No document by that id is in the working folder: creating one is not opening one (Taiga #1046), and a document
    /// another device has comes as a first replica (Taiga #1062).
    NoSuchDocument,
    /// Somebody changed, moved or is still writing the document's file: whether and how it opens again is known in a
    /// moment (D3225). To be tried again.
    FileChanging,
    /// The document has several files in the working folder and none is in use: it opens once the person has chosen one
    /// (D3229).
    SeveralFiles,
    /// The port could not be taken.
    Bind {
        /// The address asked for.
        address: std::net::SocketAddr,
        /// What the system said.
        source: std::io::Error,
    },
    /// Serving the web build and the `WebSocket`s failed.
    Serve(std::io::Error),
    /// A document's store or replica could not be opened: its file failed, or what it holds cannot be read.
    Document(Box<dyn std::error::Error + Send + Sync>),
    /// The name and the password open nobody's key slot, or one of somebody who is no user: which of them is wrong, or whether
    /// there is somebody of that name, is never said (D3194).
    WrongNameOrPassword,
    /// Somebody else is signed in to the document on this device: one user for each document and run of claudia (D3188).
    SignedInAsAnother(UserName),
    /// The password chosen for a new user is too easy to guess.
    WeakPassword,
    /// The file a document was to be made of is not held any more, or a document was made of it.
    ImportGone,
    /// Somebody was to be a user of a document without a name, or with one too long.
    NoUserName,
    /// The name and the one-time code are nobody's.
    CodeWrong,
    /// Somebody came in with the one-time code already (D3195).
    CodeUsed,
    /// A newer one-time code took the place of this one.
    CodeReplaced,
    /// Who is signed in may not do this.
    NotAllowed,
    /// Somebody is called so in the document, or invited under that name.
    NameTaken,
    /// Nobody waits under that name to come in.
    NobodyInvited,
    /// An older version of claudia made the document: nobody is a user of it.
    MadeByOlderVersion,
    /// The document is of a kind this version doesn't know (D3277).
    MadeByNewerVersion,
    /// A write to the document's store failed in this run: the document stays closed until the program restarts
    /// (D3093).
    StoreFailed,
    /// The document's host ended twice before it answered, as when it panics as it opens the document.
    DocumentHostEnded,
    /// The program is stopping: no document is opened any more.
    Stopping,
}

/// The name of a user, for the window that is told it. Never log it: what is printed for debugging leaves it out (coding
/// standards §6).
#[derive(Clone, PartialEq, Eq)]
pub struct UserName(pub String);

impl std::fmt::Debug for UserName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UserName").finish_non_exhaustive()
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Self::NewerFormat { path, found } => {
                write!(f, "{}: format {found} is newer than this program reads", path.display())
            }
            Self::Corrupt { path, reason } => write!(f, "{}: {reason}", path.display()),
            Self::NoRandomness(source) => write!(f, "no random numbers: {source}"),
            Self::Cryptography(source) => write!(f, "no key could be made: {source}"),
            Self::NoDataFolder => write!(f, "no folder for the documents: say one with --data"),
            Self::Locked { path } => write!(
                f,
                "{}: another claudia program uses this data folder; stop it, or give this one another folder",
                path.display()
            ),
            Self::WorkingFolderLocked { path } => write!(
                f,
                "{}: another claudia program uses this working folder; stop it, or set another working_folder in \
                 settings.toml",
                path.display()
            ),
            Self::NotADocumentId => write!(f, "not a document's id"),
            Self::NoSuchDocument => write!(f, "no document by that id is here"),
            Self::FileChanging => write!(f, "the document's file has just changed; it opens again in a moment"),
            Self::SeveralFiles => write!(f, "the document has several files; choose one on the front page"),
            Self::OtherDocument => write!(
                f,
                "the document's file holds another document than its folder's name says"
            ),
            Self::UnfinishedDocument => write!(f, "the document's create was not finished: it holds nothing"),
            Self::Bind { address, source } => write!(f, "cannot serve at {address}: {source}"),
            Self::Serve(source) => write!(f, "serving failed: {source}"),
            Self::Document(source) => write!(f, "the document cannot be opened: {source}"),
            Self::WrongNameOrPassword => write!(f, "the name or the password is not right"),
            Self::CodeWrong => write!(f, "the name and the code are nobody's"),
            Self::CodeUsed => write!(f, "the code has been used"),
            Self::CodeReplaced => write!(f, "a newer code took the place of this one"),
            Self::NotAllowed => write!(f, "who is signed in may not do this"),
            Self::NameTaken => write!(f, "somebody is called so in the document"),
            Self::NobodyInvited => write!(f, "nobody is invited under that name"),
            Self::SignedInAsAnother(_) => write!(
                f,
                "somebody else has opened the document on this computer; start claudia again to open it"
            ),
            Self::WeakPassword => write!(
                f,
                "a password has at least 8 characters, with a capital letter, a small letter and a digit"
            ),
            Self::ImportGone => write!(f, "the file is not held any more; choose it again to import it"),
            Self::NoUserName => write!(f, "whoever creates a document needs a name"),
            Self::MadeByOlderVersion => write!(f, "an older version of claudia made the document"),
            Self::MadeByNewerVersion => write!(f, "the document needs a newer version of claudia"),
            Self::DocumentHostEnded => write!(f, "the document could not be opened; try again"),
            Self::Stopping => write!(f, "claudia is stopping"),
            Self::StoreFailed => write!(
                f,
                "the document could not be written and is closed; start claudia again to open it"
            ),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } | Self::Bind { source, .. } | Self::Serve(source) => Some(source),
            Self::NoRandomness(source) => Some(source),
            Self::Cryptography(source) => Some(source),
            Self::Document(source) => Some(source.as_ref()),
            Self::NewerFormat { .. }
            | Self::Corrupt { .. }
            | Self::NoDataFolder
            | Self::Locked { .. }
            | Self::WorkingFolderLocked { .. }
            | Self::NotADocumentId
            | Self::NoSuchDocument
            | Self::FileChanging
            | Self::SeveralFiles
            | Self::OtherDocument
            | Self::UnfinishedDocument
            | Self::StoreFailed
            | Self::WrongNameOrPassword
            | Self::CodeWrong
            | Self::CodeUsed
            | Self::CodeReplaced
            | Self::NotAllowed
            | Self::NameTaken
            | Self::NobodyInvited
            | Self::SignedInAsAnother(_)
            | Self::WeakPassword
            | Self::NoUserName
            | Self::ImportGone
            | Self::MadeByOlderVersion
            | Self::MadeByNewerVersion
            | Self::DocumentHostEnded
            | Self::Stopping => None,
        }
    }
}

/// Turns an I/O error on `path` into the program's.
pub(crate) fn io_error(path: &Path) -> impl FnOnce(std::io::Error) -> Error + '_ {
    move |source| Error::Io {
        path: path.to_path_buf(),
        source,
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error as _;

    use super::*;

    fn io() -> std::io::Error {
        std::io::Error::other("the disk is gone")
    }

    #[test]
    fn every_error_says_what_happened_and_where() {
        let path = PathBuf::from("data/x.toml");
        let address = std::net::SocketAddr::from(([127, 0, 0, 1], 8765));
        let cases = [
            (io_error(&path)(io()), "data/x.toml: the disk is gone", true),
            (
                Error::NewerFormat {
                    path: path.clone(),
                    found: 2,
                },
                "data/x.toml: format 2 is newer than this program reads",
                false,
            ),
            (
                Error::Corrupt {
                    path: path.clone(),
                    reason: "no format 1".into(),
                },
                "data/x.toml: no format 1",
                false,
            ),
            (
                Error::Locked { path: "data".into() },
                "data: another claudia program uses this data folder; stop it, or give this one another folder",
                false,
            ),
            (
                Error::WorkingFolderLocked { path: "texts".into() },
                "texts: another claudia program uses this working folder; stop it, or set another working_folder in \
                 settings.toml",
                false,
            ),
            (
                Error::NoDataFolder,
                "no folder for the documents: say one with --data",
                false,
            ),
            (
                Error::Cryptography(claudia_encrypt::Error::System),
                "no key could be made: the system gave no random numbers or no memory",
                true,
            ),
            (Error::NotADocumentId, "not a document's id", false),
            (Error::NoSuchDocument, "no document by that id is here", false),
            (
                Error::FileChanging,
                "the document's file has just changed; it opens again in a moment",
                false,
            ),
            (
                Error::SeveralFiles,
                "the document has several files; choose one on the front page",
                false,
            ),
            (
                Error::OtherDocument,
                "the document's file holds another document than its folder's name says",
                false,
            ),
            (
                Error::UnfinishedDocument,
                "the document's create was not finished: it holds nothing",
                false,
            ),
            (
                Error::DocumentHostEnded,
                "the document could not be opened; try again",
                false,
            ),
            (Error::Stopping, "claudia is stopping", false),
            (
                Error::StoreFailed,
                "the document could not be written and is closed; start claudia again to open it",
                false,
            ),
            (
                Error::Bind { address, source: io() },
                "cannot serve at 127.0.0.1:8765: the disk is gone",
                true,
            ),
            (Error::Serve(io()), "serving failed: the disk is gone", true),
            (
                Error::Document(Box::new(io())),
                "the document cannot be opened: the disk is gone",
                true,
            ),
        ];
        for (error, said, has_source) in cases {
            assert_eq!(error.to_string(), said);
            assert_eq!(error.source().is_some(), has_source, "{said}");
        }
    }

    #[test]
    fn who_is_not_signed_in_is_told_why() {
        let cases = [
            (Error::WrongNameOrPassword, "the name or the password is not right"),
            (
                Error::SignedInAsAnother(UserName("Ana".to_owned())),
                "somebody else has opened the document on this computer; start claudia again to open it",
            ),
            (
                Error::WeakPassword,
                "a password has at least 8 characters, with a capital letter, a small letter and a digit",
            ),
            (
                Error::ImportGone,
                "the file is not held any more; choose it again to import it",
            ),
            (Error::NoUserName, "whoever creates a document needs a name"),
            (
                Error::MadeByOlderVersion,
                "an older version of claudia made the document",
            ),
            (
                Error::MadeByNewerVersion,
                "the document needs a newer version of claudia",
            ),
        ];
        for (error, said) in cases {
            assert_eq!(error.to_string(), said);
            assert!(error.source().is_none(), "{said}");
        }
    }

    #[test]
    fn no_users_name_is_in_what_an_error_prints() {
        let error = Error::SignedInAsAnother(UserName("Ana".to_owned()));
        let printed = format!("{error:?} {error}");
        assert!(printed.contains("UserName") && !printed.contains("Ana"), "{printed}");
    }

    #[test]
    fn no_randomness_is_said_with_its_cause() {
        let error = Error::NoRandomness(getrandom::Error::UNSUPPORTED);
        assert!(error.to_string().starts_with("no random numbers: "), "{error}");
        assert!(error.source().is_some());
    }
}
