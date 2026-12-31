//! The bodies of presence and previews between devices, format 2 (the design skeleton's §3.5, D3175): each a format
//! byte, then the body in `postcard`. The key and the number travel in the clear beside the body (D3162), so that in
//! M9 a device that cannot read a body still passes it on (P2P design, decision 17).

use claudia_core::replication::{AuthorId, Dot};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// The format of the bodies this build writes and reads.
pub const BODY_FORMAT: u8 = 2;

/// The most bytes of a presence or preview body: a larger one is not kept (D3163).
pub const BODY_LIMIT: usize = 64 * 1024;

/// The most bytes of a body as it travels: besides the body itself, what seals it and its opening's record (D3361).
pub const SEALED_BODY_LIMIT: usize = BODY_LIMIT + 4 * 1024;

/// The colours an author is drawn in, picked by the author's id: protocol 3's.
const COLOURS: [&str; 3] = ["#d6477a", "#2f7ec4", "#3d9a4f"];

/// The presence of one opening (D3162): who works in it and where each of its windows is. Presence with no windows
/// says the opening has no places any more, as when it closed cleanly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresenceBody {
    /// The opening's author, who is also who its record says: a presence that says another is none.
    pub author: AuthorId,
    /// The colour the author is drawn in, as `#rrggbb`.
    pub colour: String,
    /// The branch the author works on: presence is shown only to those on the same branch (D3061).
    pub branch: PresenceBranch,
    /// Where each of the opening's windows is; none: the opening has no places.
    pub windows: Vec<PeerWindowPlace>,
}

/// The branch a presence is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PresenceBranch {
    /// Main.
    Main,
    /// An offline branch, by the dot of the step that started it; one not started yet has no presence to share, as
    /// nobody else can be on it.
    Started(Dot),
}

/// Where one window of another device is, by real ids only (D3120).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerWindowPlace {
    /// The window's number in its device.
    pub window: u64,
    /// Its caret; none when it is not known.
    pub caret: Option<PresenceCaret>,
    /// Its selection, from one character to the other.
    pub selection: Option<(Dot, Dot)>,
}

/// Where a caret of another device is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PresenceCaret {
    /// At the head of the text.
    Start,
    /// Right after the character named.
    After(Dot),
    /// In the words the claim holds: the claim's preview places it (D3120: provisional ids never leave the device).
    InPreview {
        /// The claim.
        claim: Dot,
    },
}

/// The preview of one claim (D3120's `PreviewData`): `text` in place of the characters from one end of `char_range` to
/// the other, right after `after`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreviewBody {
    /// The character right before the words held; `None` at the head of the text.
    pub after: Option<Dot>,
    /// The first and the last of the words held that were there before, deleted ones included.
    pub char_range: Option<(Dot, Dot)>,
    /// What the words held read now.
    pub text: String,
    /// How many characters of `text` come before the typist's caret, in Unicode scalar values (D3123).
    pub caret: u32,
}

/// What a body that came reads as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadBody<T> {
    /// A body of this format.
    Read(T),
    /// A body of a format this build does not read, as a later one may be: passed on, not shown.
    OtherFormat,
    /// Bytes that are no body of this format: not kept.
    Malformed,
}

impl PresenceBody {
    /// The body as it travels: the format byte, then the body.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        encode(self)
    }

    /// What `bytes` read as.
    #[must_use]
    pub fn decode(bytes: &[u8]) -> ReadBody<Self> {
        decode(bytes)
    }
}

impl PreviewBody {
    /// The body as it travels: the format byte, then the body.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        encode(self)
    }

    /// What `bytes` read as.
    #[must_use]
    pub fn decode(bytes: &[u8]) -> ReadBody<Self> {
        decode(bytes)
    }
}

/// The colour `author` is drawn in.
#[must_use]
pub fn author_colour(author: AuthorId) -> &'static str {
    let index = usize::try_from(author.0 % COLOURS.len() as u64).unwrap_or(0);
    COLOURS.get(index).copied().unwrap_or(COLOURS[0])
}

fn encode(body: &impl Serialize) -> Vec<u8> {
    #[expect(
        clippy::expect_used,
        reason = "postcard writes these types to a growing vector without failing"
    )]
    let mut bytes = postcard::to_allocvec(body).expect("the bodies always encode");
    bytes.insert(0, BODY_FORMAT);
    bytes
}

fn decode<T: DeserializeOwned>(bytes: &[u8]) -> ReadBody<T> {
    match bytes.split_first() {
        Some((&BODY_FORMAT, body)) => match postcard::take_from_bytes::<T>(body) {
            Ok((value, [])) => ReadBody::Read(value),
            _ => ReadBody::Malformed,
        },
        Some(_) => ReadBody::OtherFormat,
        None => ReadBody::Malformed,
    }
}

#[cfg(test)]
mod tests {
    use claudia_core::replication::OpeningId;

    use super::*;

    fn dot(counter: u64) -> Dot {
        Dot {
            opening: OpeningId::from_random(7),
            counter,
        }
    }

    fn presence() -> PresenceBody {
        PresenceBody {
            author: AuthorId(4),
            colour: author_colour(AuthorId(4)).to_owned(),
            branch: PresenceBranch::Main,
            windows: vec![
                PeerWindowPlace {
                    window: 1,
                    caret: Some(PresenceCaret::After(dot(3))),
                    selection: Some((dot(2), dot(5))),
                },
                PeerWindowPlace {
                    window: 2,
                    caret: Some(PresenceCaret::InPreview { claim: dot(9) }),
                    selection: None,
                },
            ],
        }
    }

    #[test]
    fn a_presence_body_reads_back_as_it_was_written_after_its_format_byte() {
        let bytes = presence().encode();
        assert_eq!(bytes[0], BODY_FORMAT);
        assert_eq!(PresenceBody::decode(&bytes), ReadBody::Read(presence()));
    }

    #[test]
    fn a_preview_body_reads_back_as_it_was_written_after_its_format_byte() {
        let preview = PreviewBody {
            after: None,
            char_range: Some((dot(1), dot(4))),
            text: "brown red".to_owned(),
            caret: 9,
        };
        let bytes = preview.encode();
        assert_eq!(bytes[0], BODY_FORMAT);
        assert_eq!(PreviewBody::decode(&bytes), ReadBody::Read(preview));
    }

    #[test]
    fn a_body_of_another_format_is_told_apart_from_bytes_that_are_none() {
        let mut later = presence().encode();
        later[0] = BODY_FORMAT + 1;
        assert_eq!(PresenceBody::decode(&later), ReadBody::OtherFormat);
        assert_eq!(PresenceBody::decode(&[]), ReadBody::Malformed);
        assert_eq!(PresenceBody::decode(&[BODY_FORMAT, 0xff]), ReadBody::Malformed);
        let mut longer = presence().encode();
        longer.push(0);
        assert_eq!(PresenceBody::decode(&longer), ReadBody::Malformed);
    }

    #[test]
    fn each_author_has_one_of_the_colours() {
        assert_eq!(author_colour(AuthorId(0)), "#d6477a");
        assert_eq!(author_colour(AuthorId(4)), "#2f7ec4");
        assert_eq!(author_colour(AuthorId(5)), "#3d9a4f");
        assert_eq!(author_colour(AuthorId(u64::MAX)), "#d6477a");
    }

    #[test]
    fn a_body_may_take_64_kib() {
        assert_eq!(BODY_LIMIT, 65_536, "D3163");
        assert_eq!(SEALED_BODY_LIMIT, 69_632, "and 4 KiB for its seal");
    }
}
