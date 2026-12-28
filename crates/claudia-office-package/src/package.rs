//! Opening a package: its parts by name, each unpacked as it is read.

use std::collections::BTreeMap;
use std::io::{self, BufRead, Cursor, Read};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use flate2::Crc;
use flate2::bufread::DeflateDecoder;
use zip::{CompressionMethod, ZipArchive};

use crate::{Error, Limit, ReadLimits, Unread};

/// What every zip begins with: the signature of its first part, or of its end when it has none.
const ZIP_STARTS: [&[u8]; 2] = [b"PK\x03\x04", b"PK\x05\x06"];
/// The signature before every part in the directory of a zip.
const DIRECTORY_ENTRY: &[u8] = b"PK\x01\x02";
/// What an OLE compound file begins with: Office's files from before 2007, and its encrypted ones of today.
const COMPOUND_FILE_START: &[u8] = b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1";
/// The size of an entry in the directory of a compound file. Entries start at multiples of it, each with its name.
const COMPOUND_FILE_ENTRY: usize = 128;
/// The entry of a compound file that holds an encrypted package.
const ENCRYPTED_PACKAGE: &str = "EncryptedPackage\0";
/// How many unpacked bytes of a part are held at a time.
const BUFFER_SIZE: usize = 32_768;

/// A file opened as a package of parts.
///
/// Parts are unpacked only when they are read, and several can be read at a time. The package notes which parts were
/// read to their end: the others are what nobody looked at.
#[derive(Debug)]
pub struct Package<'a> {
    parts: BTreeMap<String, PackedPart<'a>>,
    limits: ReadLimits,
    /// What is held of the parts that were read to their end, as [`ReadLimits::held`] counts it.
    held_before: Arc<AtomicU64>,
}

/// A part as it lies in the file.
#[derive(Debug, Clone)]
struct PackedPart<'a> {
    packed: &'a [u8],
    method: CompressionMethod,
    size: u64,
    checksum: u32,
    was_read: Arc<AtomicBool>,
}

impl<'a> Package<'a> {
    /// Opens the file `bytes`.
    ///
    /// # Errors
    ///
    /// When the file is not a package, is damaged, is protected with a password or is beyond a limit of `limits`. A
    /// part that is itself damaged is found when it is read. `OpenDocument` marks encrypted parts in a part of its own
    /// format, which is for the caller to look at.
    pub fn open(bytes: &'a [u8], limits: ReadLimits) -> Result<Self, Error> {
        if exceeds(bytes.len(), limits.file_size) {
            return Err(Error::TooLarge(Limit::FileSize));
        }
        if !ZIP_STARTS.iter().any(|start| bytes.starts_with(start)) {
            return Err(what_it_is_instead(bytes));
        }
        // Counted before the zip reader makes room for them all.
        if directory_entries(bytes, limits.parts) > limits.parts {
            return Err(Error::TooLarge(Limit::Parts));
        }
        let parts = packed_parts(bytes)?;
        let unpacked = parts.values().fold(0_u64, |sum, part| sum.saturating_add(part.size));
        if unpacked > limits.unpacked_size {
            return Err(Error::TooLarge(Limit::UnpackedSize));
        }
        if parts.values().any(|part| part.unpacks_beyond(limits.ratio)) {
            return Err(Error::TooLarge(Limit::Ratio));
        }
        Ok(Self {
            parts,
            limits,
            held_before: Arc::default(),
        })
    }

    /// The names of all parts, in the order of the alphabet. Folders are not parts.
    pub fn part_names(&self) -> impl Iterator<Item = &str> {
        self.parts.keys().map(String::as_str)
    }

    /// The parts that nobody read to their end so far. Whoever reads a part to its end answers for what is in it.
    pub fn unread_parts(&self) -> impl Iterator<Item = Unread> {
        let unread = self
            .parts
            .iter()
            .filter(|(_, part)| !part.was_read.load(Ordering::Relaxed));
        unread.map(|(name, _)| Unread::part(name))
    }

    /// The part `name`, to be read.
    ///
    /// # Errors
    ///
    /// When there is no such part, or it is packed in a way office files do not use.
    pub fn part(&self, name: &str) -> Result<PackagePart<'a>, Error> {
        let part = self.parts.get(name).ok_or_else(|| Error::NoSuchPart(name.to_owned()))?;
        let unpacker: Box<dyn Read + 'a> = match part.method {
            CompressionMethod::Stored => Box::new(part.packed),
            CompressionMethod::Deflated => Box::new(DeflateDecoder::new(part.packed)),
            other => return Err(Error::damaged(name, format!("packed with {other}"))),
        };
        Ok(PackagePart {
            name: name.to_owned(),
            unpacker: Unpacker(unpacker),
            missing: part.size,
            checksum: part.checksum,
            found: Crc::new(),
            buffer: Vec::new(),
            taken: 0,
            limits: self.limits.clone(),
            was_read: Arc::clone(&part.was_read),
            held_before: Arc::clone(&self.held_before),
            failed: None,
        })
    }

    /// All bytes of the part `name`.
    ///
    /// # Errors
    ///
    /// When there is no such part, it is damaged, or the limits' stop signal said to stop.
    pub fn read_part(&self, name: &str) -> Result<Vec<u8>, Error> {
        let mut bytes = Vec::new();
        self.part(name)?
            .read_to_end(&mut bytes)
            .map_err(|error| Error::from_reading(name, &error))?;
        Ok(bytes)
    }
}

impl PackedPart<'_> {
    fn unpacks_beyond(&self, ratio: u64) -> bool {
        let packed = u64::try_from(self.packed.len()).unwrap_or(u64::MAX);
        self.size > ReadLimits::SMALL_PART && self.size > packed.saturating_mul(ratio)
    }
}

fn exceeds(length: usize, limit: u64) -> bool {
    u64::try_from(length).is_ok_and(|length| length > limit)
}

/// The error for a file that is not a zip.
fn what_it_is_instead(bytes: &[u8]) -> Error {
    let name: Vec<u8> = ENCRYPTED_PACKAGE.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let is_encrypted = bytes.starts_with(COMPOUND_FILE_START)
        && bytes.chunks(COMPOUND_FILE_ENTRY).any(|entry| entry.starts_with(&name));
    if is_encrypted {
        Error::PasswordProtected
    } else {
        Error::NotAPackage
    }
}

/// How many parts the directory of the zip `bytes` can have, counted up to one more than `limit`. The directory of a
/// package that is itself a stored part is counted too.
fn directory_entries(bytes: &[u8], limit: usize) -> usize {
    bytes
        .windows(DIRECTORY_ENTRY.len())
        .filter(|window| *window == DIRECTORY_ENTRY)
        .take(limit.saturating_add(1))
        .count()
}

/// The parts of the zip `bytes` by name.
fn packed_parts(bytes: &[u8]) -> Result<BTreeMap<String, PackedPart<'_>>, Error> {
    let damaged = |reason: String| Error::Damaged { part: None, reason };
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|error| damaged(error.to_string()))?;
    if archive.has_duplicate_names() {
        return Err(damaged("two parts have the same name".to_owned()));
    }
    let mut parts = BTreeMap::new();
    for index in 0..archive.len() {
        let file = archive
            .by_index_raw(index)
            .map_err(|error| damaged(error.to_string()))?;
        if file.encrypted() {
            return Err(Error::PasswordProtected);
        }
        let name = file.name().map_err(|error| damaged(error.to_string()))?.into_owned();
        if file.is_dir() && file.size() == 0 {
            continue;
        }
        let packed = file
            .data_start()
            .and_then(|start| slice(bytes, start, file.compressed_size()))
            .ok_or_else(|| Error::damaged(&name, "its bytes are not in the file"))?;
        let part = PackedPart {
            packed,
            method: file.compression(),
            size: file.size(),
            checksum: file.crc32(),
            was_read: Arc::default(),
        };
        if parts.insert(name, part).is_some() {
            return Err(damaged("two parts have the same name".to_owned()));
        }
    }
    Ok(parts)
}

fn slice(bytes: &[u8], start: u64, length: u64) -> Option<&[u8]> {
    let start = usize::try_from(start).ok()?;
    let end = start.checked_add(usize::try_from(length).ok()?)?;
    bytes.get(start..end)
}

/// One part of a [`Package`] while it is read. Its size and checksum are checked at its end, so what was read before
/// may still turn out to be damaged.
///
/// An [`io::Error`] of it holds an [`Error`].
#[derive(Debug)]
pub struct PackagePart<'a> {
    name: String,
    unpacker: Unpacker<'a>,
    /// How many bytes are still to come.
    missing: u64,
    checksum: u32,
    found: Crc,
    buffer: Vec<u8>,
    /// How much of the buffer was handed out.
    taken: usize,
    limits: ReadLimits,
    was_read: Arc<AtomicBool>,
    held_before: Arc<AtomicU64>,
    /// What went wrong, after which nothing more is read.
    failed: Option<Error>,
}

struct Unpacker<'a>(Box<dyn Read + 'a>);

impl std::fmt::Debug for Unpacker<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Unpacker")
    }
}

impl PackagePart<'_> {
    /// The part's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn limits(&self) -> &ReadLimits {
        &self.limits
    }

    /// What is held of the parts of its package that were read before.
    pub(crate) fn held_before(&self) -> Arc<AtomicU64> {
        Arc::clone(&self.held_before)
    }

    /// Unpacks the next bytes into the empty buffer; it stays empty at the end of the part.
    fn unpack_more(&mut self) -> Result<(), Error> {
        self.limits.stop.check()?;
        self.taken = 0;
        self.buffer.resize(BUFFER_SIZE, 0);
        let unpacked = self.unpacker.0.read(&mut self.buffer);
        let length = unpacked.map_err(|error| Error::damaged(&self.name, error))?;
        self.buffer.truncate(length);
        self.found.update(&self.buffer);
        self.missing = u64::try_from(length)
            .ok()
            .and_then(|length| self.missing.checked_sub(length))
            .ok_or_else(|| Error::damaged(&self.name, "it is longer than it says"))?;
        if length == 0 {
            self.check_end()?;
        }
        Ok(())
    }

    fn check_end(&self) -> Result<(), Error> {
        if self.missing > 0 {
            return Err(Error::damaged(&self.name, "it is shorter than it says"));
        }
        if self.found.sum() != self.checksum {
            return Err(Error::damaged(&self.name, "its checksum does not match"));
        }
        self.was_read.store(true, Ordering::Relaxed);
        Ok(())
    }
}

impl BufRead for PackagePart<'_> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        if self.taken == self.buffer.len() {
            if self.failed.is_none() {
                self.failed = self.unpack_more().err();
            }
            if let Some(error) = &self.failed {
                self.buffer.clear();
                self.taken = 0;
                return Err(error.clone().into());
            }
        }
        Ok(&self.buffer[self.taken..])
    }

    fn consume(&mut self, amount: usize) {
        self.taken = self.taken.saturating_add(amount).min(self.buffer.len());
    }
}

impl Read for PackagePart<'_> {
    fn read(&mut self, target: &mut [u8]) -> io::Result<usize> {
        let length = self.fill_buf()?.read(target)?;
        self.consume(length);
        Ok(length)
    }
}

#[cfg(test)]
mod tests;
