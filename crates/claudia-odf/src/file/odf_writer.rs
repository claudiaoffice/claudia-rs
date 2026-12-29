//! Writing an `OpenDocument` file of any kind.

use std::fmt;
use std::io::{Seek, Write};

use claudia_office_package::{Error, PackagePartWriter, PackageWriter, XmlWriter};

use super::{Manifest, ManifestEntry};
use crate::namespaces::MANIFEST;

/// The version of the format that is written. Every program of the last ten years reads it.
pub(crate) const VERSION: &str = "1.2";

/// Writes an `OpenDocument` file, part after part. The same parts give the same bytes every time.
pub struct OdfWriter<W: Write + Seek> {
    package: PackageWriter<W>,
    manifest: Manifest,
}

impl<W: Write + Seek> fmt::Debug for OdfWriter<W> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("OdfWriter")
    }
}

impl<W: Write + Seek> OdfWriter<W> {
    /// A file of the media type `media_type`, written to `target`. The type is the first part and not packed, so that other
    /// programs find it at the same place in every file.
    ///
    /// # Errors
    ///
    /// When the target cannot be written.
    pub fn new(target: W, media_type: &str) -> Result<Self, Error> {
        let mut package = PackageWriter::new(target);
        package.add_stored("mimetype", media_type.as_bytes())?;
        Ok(Self {
            package,
            manifest: Manifest {
                version: Some(VERSION.to_owned()),
                entries: vec![entry("/", media_type)],
                ..Manifest::default()
            },
        })
    }

    /// Starts the part `name`, of the media type `media_type`. It ends with the next part, or with the file.
    ///
    /// # Errors
    ///
    /// When the file has a part of this name, or the target cannot be written.
    pub fn start_part(&mut self, name: &str, media_type: &str) -> Result<PackagePartWriter<'_, W>, Error> {
        self.manifest.entries.push(entry(name, media_type));
        self.package.start_part(name)
    }

    /// Writes the manifest, and gives the target back.
    ///
    /// # Errors
    ///
    /// When the target cannot be written.
    pub fn finish(mut self) -> Result<W, Error> {
        let mut xml = XmlWriter::new(self.package.start_part(Manifest::PART)?, &[MANIFEST]);
        xml.element(&MANIFEST, "manifest", &self.manifest)?;
        xml.finish()?;
        self.package.finish()
    }
}

fn entry(path: &str, media_type: &str) -> ManifestEntry {
    ManifestEntry {
        path: Some(path.to_owned()),
        media_type: Some(media_type.to_owned()),
        ..ManifestEntry::default()
    }
}
