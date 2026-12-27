//! Writing a package.

use std::fmt;
use std::io::{self, Seek, Write};

use zip::result::ZipError;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, System, ZipWriter};

use crate::Error;

/// Writes a package, part after part, in the order they are added.
///
/// The same parts give the same bytes every time and on every system: no time, no user and no system is written.
pub struct PackageWriter<W: Write + Seek> {
    zip: ZipWriter<W>,
}

impl<W: Write + Seek> fmt::Debug for PackageWriter<W> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PackageWriter")
    }
}

impl<W: Write + Seek> PackageWriter<W> {
    /// A package written to `target`.
    pub fn new(target: W) -> Self {
        Self {
            zip: ZipWriter::new(target),
        }
    }

    /// Adds the part `name` as it is, not packed: for a part that must be readable without unpacking, or one that is
    /// packed already, such as a picture.
    ///
    /// # Errors
    ///
    /// When the package has a part of this name, or the target cannot be written.
    pub fn add_stored(&mut self, name: &str, bytes: &[u8]) -> Result<(), Error> {
        self.start(name, CompressionMethod::Stored)?
            .write_all(bytes)
            .map_err(cannot_write)
    }

    /// Adds the part `name`, packed.
    ///
    /// # Errors
    ///
    /// When the package has a part of this name, or the target cannot be written.
    pub fn add(&mut self, name: &str, bytes: &[u8]) -> Result<(), Error> {
        self.start_part(name)?.write_all(bytes).map_err(cannot_write)
    }

    /// Starts the part `name`, packed, whose bytes are then written bit by bit. It ends with the next part, or with the
    /// package.
    ///
    /// # Errors
    ///
    /// When the package has a part of this name, or the target cannot be written.
    pub fn start_part(&mut self, name: &str) -> Result<PackagePartWriter<'_, W>, Error> {
        self.start(name, CompressionMethod::Deflated)
    }

    /// Writes the directory of the package and gives the target back.
    ///
    /// # Errors
    ///
    /// When the target cannot be written.
    pub fn finish(self) -> Result<W, Error> {
        self.zip.finish().map_err(cannot_write)
    }

    fn start(&mut self, name: &str, method: CompressionMethod) -> Result<PackagePartWriter<'_, W>, Error> {
        let options = SimpleFileOptions::default()
            .compression_method(method)
            .last_modified_time(DateTime::DEFAULT)
            .system(System::Unix);
        self.zip.start_file(name, options).map_err(cannot_write)?;
        Ok(PackagePartWriter { zip: &mut self.zip })
    }
}

fn cannot_write(error: impl Into<ZipError>) -> Error {
    Error::CannotWrite(error.into().to_string())
}

/// One part of a package while it is written.
pub struct PackagePartWriter<'p, W: Write + Seek> {
    zip: &'p mut ZipWriter<W>,
}

impl<W: Write + Seek> fmt::Debug for PackagePartWriter<'_, W> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PackagePartWriter")
    }
}

impl<W: Write + Seek> Write for PackagePartWriter<'_, W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.zip.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.zip.flush()
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;
    use crate::{Package, ReadLimits};

    fn written() -> Vec<u8> {
        let mut writer = PackageWriter::new(Cursor::new(Vec::new()));
        writer.add_stored("mimetype", b"application/x-test").unwrap();
        let mut part = writer.start_part("content.xml").unwrap();
        for _ in 0..100 {
            part.write_all(b"<a>abc</a>").unwrap();
        }
        part.flush().unwrap();
        writer.add("b.txt", b"b").unwrap();
        writer.finish().unwrap().into_inner()
    }

    #[test]
    fn a_first_part_can_be_read_without_unpacking() {
        let bytes = written();
        // The local header of a zip has 30 bytes; then come the name, no extra field, and the bytes of the part.
        assert_eq!(&bytes[30..56], b"mimetypeapplication/x-test");
        assert_eq!(bytes[28..30], [0, 0], "no extra field");
        assert_eq!(bytes[6] & 0b1000, 0, "its size is in its header, not after it");
    }

    #[test]
    fn a_written_package_reads_back() {
        let bytes = written();
        assert!(bytes.len() < 600, "a part is packed");
        let package = Package::open(&bytes, ReadLimits::default()).unwrap();
        assert_eq!(
            package.part_names().collect::<Vec<_>>(),
            ["b.txt", "content.xml", "mimetype"]
        );
        assert_eq!(package.read_part("content.xml").unwrap(), b"<a>abc</a>".repeat(100));
        assert_eq!(package.read_part("mimetype").unwrap(), b"application/x-test");
    }

    #[test]
    fn the_same_parts_give_the_same_bytes() {
        assert_eq!(written(), written());
        let bytes = written();
        assert_eq!(
            bytes[10..14],
            [0, 0, 0x21, 0],
            "the first of January 1980, whatever the clock says"
        );
        let entry = bytes.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
        assert_eq!(bytes[entry + 5], 3, "the same system, whatever this one is");
    }

    #[test]
    fn a_name_is_used_once() {
        let mut writer = PackageWriter::new(Cursor::new(Vec::new()));
        writer.add("a", b"1").unwrap();
        let again = writer.add("a", b"2");
        assert!(matches!(again, Err(Error::CannotWrite(_))), "{again:?}");
    }

    /// A target that cannot be flushed.
    struct Unflushable(Cursor<Vec<u8>>);

    impl Write for Unflushable {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.write(bytes)
        }

        fn flush(&mut self) -> io::Result<()> {
            Err(io::Error::other("the disk is gone"))
        }
    }

    impl Seek for Unflushable {
        fn seek(&mut self, to: io::SeekFrom) -> io::Result<u64> {
            self.0.seek(to)
        }
    }

    #[test]
    fn flushing_a_part_reaches_the_target() {
        let mut writer = PackageWriter::new(Unflushable(Cursor::new(Vec::new())));
        assert!(writer.start_part("a").unwrap().flush().is_err());
    }

    #[test]
    fn writers_show_their_names() {
        let mut writer = PackageWriter::new(Cursor::new(Vec::new()));
        assert_eq!(format!("{writer:?}"), "PackageWriter");
        assert_eq!(format!("{:?}", writer.start_part("a").unwrap()), "PackagePartWriter");
    }
}
