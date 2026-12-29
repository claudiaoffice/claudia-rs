//! The manifest: what each part of a file is, and which ones are encrypted.

use std::collections::BTreeMap;

use claudia_office_package::xml_type;

use crate::namespaces::MANIFEST;

xml_type! {
    /// The list of all parts.
    pub struct Manifest {
        /// The version of the format.
        attribute version: String = MANIFEST "version",
        /// Each part; `/` stands for the file itself, and a name that ends with `/` for a folder.
        children entries: ManifestEntry = MANIFEST "file-entry",
    }
}
xml_type! {
    /// What a part is.
    pub struct ManifestEntry {
        /// Its name.
        attribute path: String = MANIFEST "full-path",
        /// Its media type.
        attribute media_type: String = MANIFEST "media-type",
        /// How it is encrypted, if it is.
        child encryption: Encryption = MANIFEST "encryption-data",
    }
}
xml_type! {
    /// How a part is encrypted. Nothing here can open it, so all of it is `unread`.
    pub struct Encryption {}
}

impl Manifest {
    /// Where every file has it.
    pub const PART: &'static str = "META-INF/manifest.xml";

    /// What it says of the part or the folder `path`.
    pub(crate) fn entry(&self, path: &str) -> Option<&ManifestEntry> {
        self.entries.iter().find(|entry| entry.path.as_deref() == Some(path))
    }

    /// The media type of the part or the folder `path`.
    pub(crate) fn media_type(&self, path: &str) -> Option<&str> {
        self.entry(path)?.media_type.as_deref()
    }

    /// The media types of all parts and folders.
    pub(crate) fn media_types(self) -> BTreeMap<String, String> {
        let entries = self.entries.into_iter();
        entries.filter_map(|entry| entry.path.zip(entry.media_type)).collect()
    }

    pub(crate) fn is_encrypted(&self, path: &str) -> bool {
        self.entry(path).is_some_and(|entry| entry.encryption.is_some())
    }
}
