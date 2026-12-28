use std::io::{Cursor, Write};
use std::sync::atomic::AtomicUsize;

use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::*;
use crate::{Namespace, PackageWriter, StopSignal, UnreadKind, XmlReader, xml_type};

/// A package of the parts `parts`, packed.
fn package(parts: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = PackageWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in parts {
        writer.add(name, bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

/// A package with one part, not packed.
fn stored(name: &str, bytes: &[u8]) -> Vec<u8> {
    let mut writer = PackageWriter::new(Cursor::new(Vec::new()));
    writer.add_stored(name, bytes).unwrap();
    writer.finish().unwrap().into_inner()
}

fn open(bytes: &[u8]) -> Result<Package<'_>, Error> {
    Package::open(bytes, ReadLimits::default())
}

fn refusal(bytes: &[u8], limits: ReadLimits) -> Option<Error> {
    Package::open(bytes, limits).err()
}

/// Where `sought` stands in `bytes` first.
fn position(bytes: &[u8], sought: &[u8]) -> usize {
    bytes.windows(sought.len()).position(|window| window == sought).unwrap()
}

/// Bytes that hardly pack.
fn noise(length: usize) -> Vec<u8> {
    let mut state = 1_u32;
    std::iter::repeat_with(|| {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state.to_le_bytes()[1]
    })
    .take(length)
    .collect()
}

/// A compound file whose directory names the entry `name`.
fn compound_file(name: &str) -> Vec<u8> {
    let mut file = COMPOUND_FILE_START.to_vec();
    file.resize(1024, 0);
    file.extend(name.encode_utf16().flat_map(u16::to_le_bytes));
    file.resize(2048, 0);
    file
}

fn damage(error: Option<Error>) -> String {
    match error {
        Some(Error::Damaged { part, reason }) => format!("{}: {reason}", part.unwrap_or_default()),
        other => panic!("not damaged: {other:?}"),
    }
}

fn unread(package: &Package<'_>) -> Vec<String> {
    let unread = package.unread_parts();
    unread
        .inspect(|unread| assert_eq!(unread.kind, UnreadKind::Part))
        .map(|unread| {
            assert_eq!(*unread.position.part, *unread.name.local);
            unread.name.local
        })
        .collect()
}

#[test]
fn parts_are_read_by_name_and_several_at_a_time() {
    let long = noise(100_000);
    let bytes = package(&[("a/b.xml", b"<b/>"), ("c.bin", &long)]);
    let package = open(&bytes).unwrap();
    let (mut b, mut c) = (package.part("a/b.xml").unwrap(), package.part("c.bin").unwrap());
    assert_eq!(b.name(), "a/b.xml");
    let mut first = [0; 2];
    c.read_exact(&mut first).unwrap();
    let mut read = String::new();
    b.read_to_string(&mut read).unwrap();
    let mut rest = Vec::new();
    c.read_to_end(&mut rest).unwrap();
    assert_eq!(
        (read.as_str(), first.as_slice(), rest.as_slice()),
        ("<b/>", &long[..2], &long[2..])
    );
}

#[test]
fn a_part_that_is_not_there_is_named() {
    let bytes = package(&[]);
    assert_eq!(
        open(&bytes).unwrap().read_part("x").err(),
        Some(Error::NoSuchPart("x".into()))
    );
}

#[test]
fn a_part_counts_as_unread_until_its_end_was_seen() {
    let bytes = package(&[("a", &noise(100_000)), ("b", b"b"), ("c", b"c")]);
    let package = open(&bytes).unwrap();
    package.read_part("b").unwrap();
    let mut a = package.part("a").unwrap();
    a.read_exact(&mut [0; 10]).unwrap();
    assert_eq!(unread(&package), ["a", "c"]);
    a.read_to_end(&mut Vec::new()).unwrap();
    assert_eq!(unread(&package), ["c"]);
}

#[test]
fn folders_are_not_parts_but_a_folder_with_bytes_is() {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    writer.add_directory("folder/", SimpleFileOptions::default()).unwrap();
    writer.start_file("odd/", SimpleFileOptions::default()).unwrap();
    writer.write_all(b"words").unwrap();
    let bytes = writer.finish().unwrap().into_inner();
    let package = open(&bytes).unwrap();
    assert_eq!(package.part_names().collect::<Vec<_>>(), ["odd/"]);
}

#[test]
fn a_file_that_is_no_zip_is_not_a_package() {
    for bytes in [&b""[..], b"PK", b"%PDF-1.7", b"plain words"] {
        assert_eq!(refusal(bytes, ReadLimits::default()), Some(Error::NotAPackage));
    }
}

#[test]
fn an_encrypted_office_file_is_told_from_an_old_one() {
    let protected = compound_file("EncryptedPackage");
    assert_eq!(
        refusal(&protected, ReadLimits::default()),
        Some(Error::PasswordProtected)
    );
    for old in ["WordDocument", "EncryptedPackageOfAnother"] {
        assert_eq!(
            refusal(&compound_file(old), ReadLimits::default()),
            Some(Error::NotAPackage)
        );
    }
    let not_a_compound_file = &protected[128..];
    assert_eq!(
        refusal(not_a_compound_file, ReadLimits::default()),
        Some(Error::NotAPackage)
    );
}

#[test]
fn a_zip_with_an_encrypted_part_is_protected() {
    let mut bytes = package(&[("a", b"a")]);
    let entry = position(&bytes, DIRECTORY_ENTRY);
    bytes[entry + 8] |= 1;
    assert_eq!(refusal(&bytes, ReadLimits::default()), Some(Error::PasswordProtected));
}

#[test]
fn a_package_cut_short_is_damaged() {
    let bytes = package(&[("a", b"abc")]);
    let refused = damage(refusal(&bytes[..bytes.len() - 30], ReadLimits::default()));
    assert!(refused.starts_with(": "), "{refused}");
}

#[test]
fn two_parts_of_one_name_are_damage_as_one_of_them_would_be_lost() {
    let mut bytes = package(&[("a.xml", b"first"), ("b.xml", b"other")]);
    while let Some(at) = bytes.windows(5).position(|window| window == b"b.xml") {
        bytes[at] = b'a';
    }
    assert_eq!(
        damage(refusal(&bytes, ReadLimits::default())),
        ": two parts have the same name"
    );
}

#[test]
fn a_part_whose_bytes_changed_is_damaged() {
    let mut bytes = stored("a", b"abcdef");
    let at = position(&bytes, b"abcdef");
    bytes[at] = b'x';
    let package = open(&bytes).unwrap();
    assert_eq!(damage(package.read_part("a").err()), "a: its checksum does not match");
    assert_eq!(unread(&package), ["a"]);
}

#[test]
fn a_part_that_does_not_unpack_is_damaged() {
    let mut bytes = package(&[("a", &noise(1000))]);
    // Behind the header of 30 bytes and the name: the first byte of the packed part, now of a kind that does not exist.
    bytes[31] = 0xFF;
    let read = open(&bytes).unwrap().read_part("a").err();
    assert!(damage(read).starts_with("a: "));
}

/// The package `bytes` of one part, whose directory now says the part has `size` bytes unpacked.
fn with_size(mut bytes: Vec<u8>, size: u32) -> Vec<u8> {
    let entry = position(&bytes, DIRECTORY_ENTRY);
    bytes[entry + 24..entry + 28].copy_from_slice(&size.to_le_bytes());
    bytes
}

#[test]
fn a_part_that_lies_about_its_size_is_damaged() {
    let long = with_size(package(&[("a", b"abcdef")]), 5);
    assert_eq!(
        damage(open(&long).unwrap().read_part("a").err()),
        "a: it is longer than it says"
    );
    let short = with_size(package(&[("a", b"abcdef")]), 7);
    assert_eq!(
        damage(open(&short).unwrap().read_part("a").err()),
        "a: it is shorter than it says"
    );
}

#[test]
fn a_part_that_failed_gives_no_bytes_ever_after() {
    let bytes = with_size(package(&[("a", b"abcdef")]), 5);
    let package = open(&bytes).unwrap();
    let mut part = package.part("a").unwrap();
    for _ in 0..2 {
        let error = part.read(&mut [0; 10]).unwrap_err();
        assert_eq!(
            Error::from_reading("a", &error),
            Error::damaged("a", "it is longer than it says")
        );
    }
}

#[test]
fn a_part_packed_in_another_way_is_damaged() {
    let mut bytes = package(&[("a", b"abcdef")]);
    let entry = position(&bytes, DIRECTORY_ENTRY);
    bytes[entry + 10] = 9;
    let read = damage(open(&bytes).unwrap().read_part("a").err());
    assert!(read.starts_with("a: packed with "), "{read}");
}

#[test]
fn a_file_is_refused_beyond_its_size_and_read_at_it() {
    let bytes = package(&[("a", b"a")]);
    let limits = |file_size| ReadLimits {
        file_size,
        ..ReadLimits::default()
    };
    let size = bytes.len() as u64;
    assert_eq!(refusal(&bytes, limits(size)), None);
    assert_eq!(
        refusal(&bytes, limits(size - 1)),
        Some(Error::TooLarge(Limit::FileSize))
    );
}

#[test]
fn the_parts_together_are_held_to_the_unpacked_size() {
    let bytes = package(&[("a", &[0; 600]), ("b", &[0; 400])]);
    let limits = |unpacked_size| ReadLimits {
        unpacked_size,
        ..ReadLimits::default()
    };
    assert_eq!(refusal(&bytes, limits(1000)), None);
    assert_eq!(refusal(&bytes, limits(999)), Some(Error::TooLarge(Limit::UnpackedSize)));
}

#[test]
fn a_large_part_is_held_to_the_ratio_and_a_small_one_is_not() {
    let small = package(&[("a", &vec![0; 1 << 20])]);
    assert_eq!(refusal(&small, ReadLimits::default()), None);
    let large = package(&[("a", &vec![0; (1 << 20) + 1])]);
    assert_eq!(
        refusal(&large, ReadLimits::default()),
        Some(Error::TooLarge(Limit::Ratio))
    );
    let same_size = stored("a", &vec![0; (1 << 20) + 1]);
    let not_packed_at_all = ReadLimits {
        ratio: 1,
        ..ReadLimits::default()
    };
    assert_eq!(refusal(&same_size, not_packed_at_all), None);
}

#[test]
fn a_file_is_refused_beyond_its_number_of_parts_and_read_at_it() {
    let bytes = package(&[("a", b""), ("b", b""), ("c", b"")]);
    let limits = |parts| ReadLimits {
        parts,
        ..ReadLimits::default()
    };
    assert_eq!(refusal(&bytes, limits(3)), None);
    assert_eq!(refusal(&bytes, limits(2)), Some(Error::TooLarge(Limit::Parts)));
}

#[test]
fn reading_stops_when_the_signal_says_so() {
    let asked = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&asked);
    let limits = ReadLimits {
        stop: StopSignal::new(move || counter.fetch_add(1, Ordering::Relaxed) == 2),
        ..ReadLimits::default()
    };
    let bytes = package(&[("a", &noise(200_000))]);
    let package = Package::open(&bytes, limits).unwrap();
    assert_eq!(package.read_part("a").err(), Some(Error::Stopped));
    assert_eq!(asked.load(Ordering::Relaxed), 3);
}

#[test]
fn a_part_shows_what_it_is() {
    let bytes = package(&[("a", b"a")]);
    let shown = format!("{:?}", open(&bytes).unwrap().part("a").unwrap());
    assert!(shown.contains("Unpacker") && shown.contains("\"a\""), "{shown}");
}

xml_type! {
    /// A box, with another in it.
    struct Nested {
        /// The other.
        child inner: Box<Nested> = "a",
    }
}

fn read_xml(bytes: &[u8], depth: usize) -> (Result<Nested, Error>, Vec<String>) {
    let limits = ReadLimits {
        depth,
        ..ReadLimits::default()
    };
    let package = Package::open(bytes, limits).unwrap();
    let xml = XmlReader::new(package.part("a.xml").unwrap());
    (xml.read_root(&Namespace::NONE, "a"), unread(&package))
}

#[test]
fn xml_is_read_from_a_part_under_its_limits_and_the_part_counts_as_read() {
    let bytes = package(&[("a.xml", b"<a><a/></a>\n")]);
    let (value, left) = read_xml(&bytes, 2);
    assert!(value.unwrap().inner.is_some());
    assert_eq!(left, Vec::<String>::new());
    let (value, left) = read_xml(&bytes, 1);
    assert_eq!(value, Err(Error::TooLarge(Limit::Depth)));
    assert_eq!(left, ["a.xml"]);
}

#[test]
fn damage_to_a_part_is_found_when_its_xml_is_read() {
    let mut bytes = stored("a.xml", b"<a x='1'/>");
    let at = position(&bytes, b"1'/>");
    bytes[at] = b'2';
    let (value, left) = read_xml(&bytes, 9);
    assert_eq!(damage(value.err()), "a.xml: its checksum does not match");
    assert_eq!(left, ["a.xml"]);
}

/// What is kept of one part is there while the next is read.
#[test]
fn what_is_kept_of_all_parts_is_together_held_to_its_limit() {
    let one: &[u8] = b"<a><b/><b/></a>";
    let bytes = package(&[("1.xml", one), ("2.xml", one)]);
    let read = |held| {
        let limits = ReadLimits {
            held,
            ..ReadLimits::default()
        };
        let package = Package::open(&bytes, limits)?;
        for name in ["1.xml", "2.xml"] {
            let mut xml = XmlReader::new(package.part(name)?);
            let root = xml.root()?;
            xml.capture(root)?;
            xml.finish()?;
        }
        Ok(())
    };
    // Three elements in each part, each with a start tag of one letter.
    let of_both = 2 * 3 * (ReadLimits::HELD_NAME + 1);
    assert_eq!(read(of_both - 1), Err(Error::TooLarge(Limit::Held)));
    assert_eq!(read(of_both), Ok(()));
}
