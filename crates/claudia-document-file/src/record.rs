//! The lines of a document's file (D3087): the first names the format; each other is one record, checked by the
//! CRC-32C of its bytes before `,"crc"`.

use std::path::Path;

use claudia_core::replication::{Dot, OpeningId};
use claudia_core::storage::{
    BlobAddress, KeySlotHash, PeopleRecordId, SealedKeySlot, SealedLock, SealedOpening, SealedPeopleRecord, SealedStep,
    TakeBack,
};
use serde::{Deserialize, Serialize};

use crate::Error;
use crate::base64;
use crate::crc::crc32c;

/// The format of the document's file and its saved session that this version writes and reads (D3087, D3088, D3203).
pub const FORMAT: u16 = 4;

/// The kind the first line of a document's file names.
pub(crate) const DOCUMENT: &str = "document-store";

/// The first line of the file of the document `document`, its line feed included: which document it is stands there, as its creating step may
/// be missing in a file somebody changed (D3274).
pub(crate) fn header(document: Dot) -> String {
    let Dot { opening, counter } = document;
    format!("{{\"claudia\":{FORMAT},\"kind\":\"{DOCUMENT}\",\"id\":\"{opening:x}-{counter:x}\"}}\n")
}

/// Whether `line` is the beginning of a first line of this format, cut short by a crash.
pub(crate) fn begins_a_header(line: &[u8]) -> bool {
    let some = header(Dot {
        opening: OpeningId::from_random(0),
        counter: 1,
    });
    // Up to where the document's id begins.
    let fixed = some.find("\"id\":\"").map_or(some.len(), |at| at + 6);
    let common = line.len().min(fixed);
    line[..common] == some.as_bytes()[..common]
}

/// The document that `line`, the first of the file at `path`, names, in this format.
pub(crate) fn check_header(line: &[u8], path: &Path) -> Result<Dot, Error> {
    /// The fields of the first line; that it is written as this version writes it is checked by writing it again.
    #[derive(Deserialize)]
    struct Header {
        id: String,
    }
    let named = serde_json::from_slice::<Header>(line).ok().and_then(|header| {
        let (opening, counter) = header.id.split_once('-')?;
        Some(Dot {
            opening: opening.parse().ok()?,
            counter: u64::from_str_radix(counter, 16).ok()?,
        })
    });
    if let Some(document) = named.filter(|&document| line == self::header(document).as_bytes()) {
        return Ok(document);
    }
    check_format(line, path)?;
    Err(Error::Corrupt {
        path: path.to_owned(),
        reason: "it is not a file of this store",
    })
}

/// Checks that `json`, of the file at `path`, names no other format than this version's; one that names none passes.
pub(crate) fn check_format(json: &[u8], path: &Path) -> Result<(), Error> {
    let path = || path.to_owned();
    match format_of(json) {
        Some(found) if found > FORMAT => Err(Error::NewerFormat { path: path(), found }),
        Some(found) if found < FORMAT => Err(Error::OlderFormat { path: path(), found }),
        _ => Ok(()),
    }
}

/// The format `json` names in its field `claudia`, whatever else it holds, as a newer format may hold more.
fn format_of(json: &[u8]) -> Option<u16> {
    /// The one field every format keeps.
    #[derive(Deserialize)]
    struct Format {
        claudia: u16,
    }
    serde_json::from_slice::<Format>(json).ok().map(|format| format.claudia)
}

/// What one line after the first holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Record {
    /// A sealed step.
    Step(SealedStep),
    /// A sealed lock claim or release.
    Lock(SealedLock),
    /// Who opened a replica (D3196).
    Opening(SealedOpening),
    /// Of an opening, only the first of its steps and lock entries before this line are here, as many as it says (D3274).
    TakeBack(TakeBack),
    /// The lock entries named, forgotten, and the floor kept in place of the one before.
    Prune {
        /// The entries forgotten, of those before this line.
        ids: Vec<Dot>,
        /// How far the lock stream went, sealed.
        floor: Vec<u8>,
    },
    /// A blob at its address.
    Blob {
        /// The address the caller gave.
        address: BlobAddress,
        /// The blob.
        bytes: Vec<u8>,
    },
    /// A people record (D3203).
    People(SealedPeopleRecord),
    /// A key slot (D3203).
    KeySlot(SealedKeySlot),
    /// The key slots named, forgotten for good, before and after this line (D3203).
    DropKeySlots(Vec<KeySlotHash>),
}

/// `record` as a line of the file, its line feed included.
pub(crate) fn line(record: &Record) -> Vec<u8> {
    let fields = match record {
        Record::Step(step) => Fields::Step {
            id: Id::of(step.id),
            b: base64::encode(&step.bytes),
        },
        Record::Lock(entry) => Fields::Lock {
            id: Id::of(entry.id),
            b: base64::encode(&entry.bytes),
        },
        Record::Opening(record) => Fields::Opening {
            id: format!("{:x}", record.id),
            b: base64::encode(&record.bytes),
        },
        Record::TakeBack(back) => Fields::TakeBack {
            o: format!("{:x}", back.opening),
            record: back.record,
            steps: back.steps,
            locks: back.locks,
        },
        Record::Prune { ids, floor } => Fields::Prune {
            ids: ids.iter().copied().map(Id::of).collect(),
            floor: base64::encode(floor),
        },
        Record::Blob { address, bytes } => Fields::Blob {
            address: hex(&address.0),
            b: base64::encode(bytes),
        },
        Record::People(record) => Fields::People {
            id: hex(&record.id.0),
            b: base64::encode(&record.bytes),
        },
        Record::KeySlot(slot) => Fields::KeySlot {
            hash: hex(&slot.hash.0),
            b: base64::encode(&slot.bytes),
        },
        Record::DropKeySlots(hashes) => Fields::DropKeySlots {
            hashes: hashes.iter().map(|hash| hex(&hash.0)).collect(),
        },
    };
    // Strings, numbers and lists of them always serialise.
    let mut text = serde_json::to_string(&fields).unwrap_or_default();
    text.pop(); // The closing brace: the CRC is the last field.
    let crc = crc32c(text.as_bytes());
    format!("{text}{CRC_FIELD}{crc:08x}\"}}\n").into_bytes()
}

/// The record `line` holds, its line feed included, or `None` when the line is not one this version writes, whole and
/// with its CRC right.
pub(crate) fn parse(line: &[u8]) -> Option<Record> {
    let body = line.strip_suffix(b"\n")?;
    let (text, suffix) = body.split_at_checked(body.len().checked_sub(CRC_SUFFIX)?)?;
    let digits = suffix.strip_prefix(CRC_FIELD.as_bytes())?.strip_suffix(b"\"}")?;
    if u32::from_str_radix(std::str::from_utf8(lower_hex(digits, 8)?).ok()?, 16).ok()? != crc32c(text) {
        return None;
    }
    let mut json = text.to_vec();
    json.push(b'}');
    Some(match serde_json::from_slice::<Fields>(&json).ok()? {
        Fields::Step { id, b } => Record::Step(SealedStep {
            id: id.dot()?,
            bytes: base64::decode(&b)?,
        }),
        Fields::Lock { id, b } => Record::Lock(SealedLock {
            id: id.dot()?,
            bytes: base64::decode(&b)?,
        }),
        Fields::Opening { id, b } => Record::Opening(SealedOpening {
            id: id.parse().ok()?,
            bytes: base64::decode(&b)?,
        }),
        Fields::TakeBack {
            o,
            record,
            steps,
            locks,
        } => Record::TakeBack(TakeBack {
            opening: o.parse().ok()?,
            record,
            steps,
            locks,
        }),
        Fields::Prune { ids, floor } => Record::Prune {
            ids: ids.iter().map(Id::dot).collect::<Option<_>>()?,
            floor: base64::decode(&floor)?,
        },
        Fields::Blob { address, b } => Record::Blob {
            address: BlobAddress(unhex(&address)?),
            bytes: base64::decode(&b)?,
        },
        Fields::People { id, b } => Record::People(SealedPeopleRecord {
            id: PeopleRecordId(unhex(&id)?),
            bytes: base64::decode(&b)?,
        }),
        Fields::KeySlot { hash, b } => Record::KeySlot(SealedKeySlot {
            hash: KeySlotHash(unhex(&hash)?),
            bytes: base64::decode(&b)?,
        }),
        Fields::DropKeySlots { hashes } => Record::DropKeySlots(
            hashes
                .iter()
                .map(|hash| unhex(hash).map(KeySlotHash))
                .collect::<Option<_>>()?,
        ),
    })
}

/// What comes before a line's CRC.
const CRC_FIELD: &str = ",\"crc\":\"";

/// How long the end of a line is, from `,"crc"` to the closing brace.
const CRC_SUFFIX: usize = CRC_FIELD.len() + 8 + 2;

/// A record's fields as the line writes them, its type first.
#[derive(Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "kebab-case", deny_unknown_fields)]
enum Fields {
    Step {
        id: Id,
        b: String,
    },
    Lock {
        id: Id,
        b: String,
    },
    Opening {
        id: String,
        b: String,
    },
    TakeBack {
        o: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        record: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        steps: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        locks: Option<usize>,
    },
    Prune {
        ids: Vec<Id>,
        floor: String,
    },
    Blob {
        address: String,
        b: String,
    },
    People {
        id: String,
        b: String,
    },
    KeySlot {
        hash: String,
        b: String,
    },
    DropKeySlots {
        hashes: Vec<String>,
    },
}

/// A dot as a line writes it: the opening id as 32 hexadecimal digits, as JSON's numbers stop at 2⁵³, and the counter.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Id {
    o: String,
    n: u64,
}

impl Id {
    fn of(dot: Dot) -> Self {
        Self {
            o: format!("{:x}", dot.opening),
            n: dot.counter,
        }
    }

    fn dot(&self) -> Option<Dot> {
        Some(Dot {
            opening: self.o.parse().ok()?,
            counter: self.n,
        })
    }
}

/// `bytes` as lowercase hexadecimal digits.
fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    bytes
        .iter()
        .flat_map(|byte| [DIGITS[usize::from(byte >> 4)], DIGITS[usize::from(byte & 0xf)]])
        .map(char::from)
        .collect()
}

/// The `N` bytes written as `2 * N` lowercase hexadecimal digits in `digits`.
fn unhex<const N: usize>(digits: &str) -> Option<[u8; N]> {
    let digits = lower_hex(digits.as_bytes(), 2 * N)?;
    let mut bytes = [0; N];
    for (byte, pair) in bytes.iter_mut().zip(digits.chunks(2)) {
        *byte = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
    }
    Some(bytes)
}

/// `digits`, when they are `length` lowercase hexadecimal digits, as this version writes them.
fn lower_hex(digits: &[u8], length: usize) -> Option<&[u8]> {
    (digits.len() == length && digits.iter().all(|digit| matches!(digit, b'0'..=b'9' | b'a'..=b'f'))).then_some(digits)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANA: OpeningId = OpeningId::from_random(0x00ab_cdef_0123_4567);

    fn records() -> [Record; 9] {
        let id = Dot {
            opening: ANA,
            counter: 17,
        };
        [
            Record::Step(SealedStep {
                id,
                bytes: vec![1, 2, 3],
            }),
            Record::Lock(SealedLock { id, bytes: vec![] }),
            Record::Opening(SealedOpening {
                id: ANA,
                bytes: vec![4, 5],
            }),
            Record::TakeBack(TakeBack {
                opening: ANA,
                record: true,
                steps: Some(16),
                locks: None,
            }),
            Record::Prune {
                ids: vec![
                    id,
                    Dot {
                        opening: ANA,
                        counter: u64::MAX,
                    },
                ],
                floor: vec![9],
            },
            Record::Blob {
                address: BlobAddress([0xa5; 32]),
                bytes: b"picture".to_vec(),
            },
            Record::People(SealedPeopleRecord {
                id: PeopleRecordId([0xb6; 32]),
                bytes: b"Ana".to_vec(),
            }),
            Record::KeySlot(SealedKeySlot {
                hash: KeySlotHash([0xc7; 32]),
                bytes: vec![1, 2, 3],
            }),
            Record::DropKeySlots(vec![KeySlotHash([0xd8; 32]), KeySlotHash([0xe9; 32])]),
        ]
    }

    /// The CRC was worked out apart from this code, by a few lines of Python.
    #[test]
    fn a_step_is_written_as_the_format_says() {
        let [step, ..] = records();
        assert_eq!(
            String::from_utf8(line(&step)).unwrap(),
            "{\"t\":\"step\",\"id\":{\"o\":\"000000000000000000abcdef01234567\",\"n\":17},\"b\":\"AQID\",\"crc\":\"4eb0e358\"}\n"
        );
    }

    #[test]
    fn people_records_and_key_slots_are_written_as_the_format_says() {
        let [.., people, key_slot, dropped] = records();
        let text = |record| {
            let line = String::from_utf8(line(&record)).unwrap();
            line[..line.len() - CRC_SUFFIX - 1].to_owned()
        };
        assert_eq!(
            text(people),
            format!("{{\"t\":\"people\",\"id\":\"{}\",\"b\":\"QW5h\"", "b6".repeat(32))
        );
        assert_eq!(
            text(key_slot),
            format!("{{\"t\":\"key-slot\",\"hash\":\"{}\",\"b\":\"AQID\"", "c7".repeat(32))
        );
        assert_eq!(
            text(dropped),
            format!(
                "{{\"t\":\"drop-key-slots\",\"hashes\":[\"{}\",\"{}\"]",
                "d8".repeat(32),
                "e9".repeat(32)
            )
        );
    }

    #[test]
    fn every_record_comes_back_from_its_line() {
        for record in records() {
            assert_eq!(parse(&line(&record)), Some(record));
        }
    }

    #[test]
    fn a_line_cut_short_or_changed_is_not_a_record() {
        let [step, ..] = records();
        let whole = line(&step);
        for end in 0..whole.len() {
            assert_eq!(parse(&whole[..end]), None, "cut at {end}");
        }
        for at in 0..whole.len() - 1 {
            let mut changed = whole.clone();
            changed[at] ^= 0x01;
            assert_eq!(parse(&changed), None, "changed at {at}");
        }
    }

    /// `text` with its CRC, as a line.
    fn signed(text: &str) -> Vec<u8> {
        format!("{text},\"crc\":\"{:08x}\"}}\n", crate::crc::crc32c(text.as_bytes())).into_bytes()
    }

    #[test]
    fn a_line_with_its_crc_right_that_this_version_does_not_write_is_not_a_record() {
        assert!(
            parse(&signed(
                "{\"t\":\"step\",\"id\":{\"o\":\"000000000000000000abcdef01234567\",\"n\":17},\"b\":\"AQID\""
            ))
            .is_some()
        );
        for text in [
            "{\"t\":\"step\",\"id\":{\"o\":\"000000000000000000abcdef01234567\",\"n\":17},\"b\":\"AQID\",\"more\":1",
            "{\"t\":\"note\",\"id\":{\"o\":\"000000000000000000abcdef01234567\",\"n\":17},\"b\":\"AQID\"",
            "{\"t\":\"step\",\"id\":{\"o\":\"00ABCDEF01234567\",\"n\":17},\"b\":\"AQID\"",
            "{\"t\":\"step\",\"id\":{\"o\":\"abcdef01234567\",\"n\":17},\"b\":\"AQID\"",
            "{\"t\":\"step\",\"id\":{\"o\":\"000000000000000000abcdef01234567\",\"n\":-1},\"b\":\"AQID\"",
            "{\"t\":\"step\",\"id\":{\"o\":\"000000000000000000abcdef01234567\",\"n\":17},\"b\":\"AQI\"",
            "{\"t\":\"blob\",\"address\":\"a5\",\"b\":\"AQID\"",
            "{\"t\":\"people\",\"id\":\"b6\",\"b\":\"AQID\"",
            "{\"t\":\"key-slot\",\"hash\":\"c7\",\"b\":\"AQID\"",
            "{\"t\":\"drop-key-slots\",\"hashes\":[\"d8\"]",
            "{\"t\":\"step\"",
            "[1",
        ] {
            assert_eq!(parse(&signed(text)), None, "{text}");
        }
    }
}
