//! The bytes of the peer protocol, version 1.1 (D3160, D3202, D3272), inside TLS: the preamble, then frames, each a `u32` length,
//! big-endian, a byte naming the message's kind and the message in `postcard`. Reading is a reader that is given bytes
//! as they come and gives back whole frames, so that it knows no socket and counts every byte that came (D3164).

use claudia_core::replication::{Dot, OpeningId, VersionVector};
use claudia_core::storage::{SealedLock, SealedOpening, SealedStep};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::host::{Acknowledgement, Have, LockEntries, PeopleBytes, PeopleHave};

mod naming;
mod places;
mod reader;

pub use claudia_encrypt::{ConnectionEnd, DeviceId, DocumentTag};
pub use naming::DocumentNaming;
pub use places::{DeviceHello, NAME_LIMIT, Offer, OfferAnswer, OfferId, OfferedApp, OfferedDocument};
pub use reader::{FrameReader, preamble};

/// The major version of the peer protocol this build speaks: the first inside TLS (D3187).
pub const MAJOR: u16 = 1;

/// The minor version of the peer protocol this build speaks.
pub const MINOR: u16 = 1;

/// The longest frame, read from its length before anything of it is kept (D3163).
pub const FRAME_LIMIT: usize = 5 * 1024 * 1024;

/// The most bytes of one sealed step or lock entry (D3163): the kernel's, which refuses to make a larger one.
pub const SEALED_LIMIT: usize = claudia_core::storage::SEALED_LIMIT;

/// The most bytes of one opening's record.
pub const OPENING_LIMIT: usize = 8 * 1024;

/// The most records of openings in one frame.
pub const OPENINGS_LIMIT: usize = 256;

/// The longest frame before the hello came: a hello is far shorter, so that an end that is no device cannot make the
/// other keep a frame of [`FRAME_LIMIT`] before it said what it is (D3165).
pub const HELLO_FRAME_LIMIT: usize = 4 * 1024;

/// The bytes the preamble starts with.
pub(super) const MAGIC: &[u8; 8] = b"claudia\0";

/// The bytes of the length before each frame.
const LENGTH: usize = 4;

/// The first frame each end sends on a connection that carries a document (D3161).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    /// The document, named by the tag this end makes of it on this connection, so that a device that does not have it
    /// learns nothing (D3187, D3202).
    pub document: DocumentTag,
    /// The end's program run id for the document, its 8 bytes, the most significant first (D3161).
    pub program_run: [u8; 8],
    /// The step formats the end reads (D3052).
    pub step_formats: Vec<u8>,
}

/// The byte naming each kind of message (D3165), in the order of D3162's table; 0 is never one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    /// [`Message::Hello`].
    Hello = 1,
    /// [`Message::Have`].
    Have = 2,
    /// [`Message::Steps`].
    Steps = 3,
    /// [`Message::Locks`].
    Locks = 4,
    /// [`Message::CaughtUp`].
    CaughtUp = 5,
    /// [`Message::Acknowledgement`].
    Acknowledgement = 6,
    /// [`Message::Presence`].
    Presence = 7,
    /// [`Message::Preview`].
    Preview = 8,
    /// [`Message::Ping`].
    Ping = 9,
    /// [`Message::Closing`].
    Closing = 10,
    /// [`Message::DeviceHello`].
    DeviceHello = 11,
    /// [`Message::Tags`].
    Tags = 12,
    /// [`Message::Offer`].
    Offer = 13,
    /// [`Message::OfferAnswer`].
    OfferAnswer = 14,
    /// [`Message::OfferWithdrawn`].
    OfferWithdrawn = 15,
    /// [`Message::OfferedDocument`].
    OfferedDocument = 16,
    /// [`Message::PeopleHave`].
    PeopleHave = 17,
    /// [`Message::People`].
    People = 18,
    /// [`Message::Openings`].
    Openings = 19,
}

/// Why an end closes a connection (D3162), each with its byte (D3165).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClosingReason {
    /// Its preamble names another version.
    Version,
    /// The document the hello names is not here.
    NotHere,
    /// The hello came from the end itself: "self" in D3161.
    ReachedItself,
    /// The two devices have another connection for the document (D3161).
    Twice,
    /// The other reads none of the step formats of the steps here (D3161).
    StepFormat,
    /// The other sent more than a limit allows (D3163).
    Limit,
    /// The other sent what is no message of this version (D3163).
    Malformed,
    /// No byte came, or writing made no progress, for too long (D3164).
    Quiet,
    /// The end's program stops.
    Stopping,
    /// The other device is no place of this one, and asked for more than its name and id (D3187).
    NoPlace,
    /// A reason this version does not know, by its byte: logged, not refused.
    Unknown(u8),
}

impl Kind {
    const ALL: [Self; 19] = [
        Self::Hello,
        Self::Have,
        Self::Steps,
        Self::Locks,
        Self::CaughtUp,
        Self::Acknowledgement,
        Self::Presence,
        Self::Preview,
        Self::Ping,
        Self::Closing,
        Self::DeviceHello,
        Self::Tags,
        Self::Offer,
        Self::OfferAnswer,
        Self::OfferWithdrawn,
        Self::OfferedDocument,
        Self::PeopleHave,
        Self::People,
        Self::Openings,
    ];

    /// The kind `byte` names, if this version knows it.
    fn of_byte(byte: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|&kind| kind as u8 == byte)
    }
}

impl ClosingReason {
    const KNOWN: [Self; 10] = [
        Self::Version,
        Self::NotHere,
        Self::ReachedItself,
        Self::Twice,
        Self::StepFormat,
        Self::Limit,
        Self::Malformed,
        Self::Quiet,
        Self::Stopping,
        Self::NoPlace,
    ];

    fn byte(self) -> u8 {
        match self {
            Self::Unknown(byte) => byte,
            known => (1..)
                .zip(Self::KNOWN)
                .find(|&(_, reason)| reason == known)
                .map_or(0, |(byte, _)| byte),
        }
    }

    fn of_byte(byte: u8) -> Self {
        (1..)
            .zip(Self::KNOWN)
            .find(|&(known, _)| known == byte)
            .map_or(Self::Unknown(byte), |(_, reason)| reason)
    }
}

/// A message this build sends and takes in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// The hello (D3161).
    Hello(Hello),
    /// What the end has stored and delivered (D3162).
    Have(Have),
    /// Sealed steps, as their store keeps them (D3160).
    Steps(Vec<SealedStep>),
    /// Sealed lock entries, as their store keeps them, and in catch-up the sealed floor (D3162, D3167).
    Locks(LockEntries),
    /// The end has sent all the other lacked: live steps follow (D3162).
    CaughtUp,
    /// What a replica acknowledged, passed on as it came (D3162, D3167).
    Acknowledgement(Acknowledgement),
    /// The presence of one opening (D3162): its key and number in the clear, its body as it came (D3175).
    Presence {
        /// The opening.
        opening: OpeningId,
        /// A number that grows with each presence of the opening.
        number: u64,
        /// The body, its format byte first.
        body: Vec<u8>,
    },
    /// The preview of one claim (D3162): its key and number in the clear, its body as it came (D3175).
    Preview {
        /// The claim's id.
        claim: Dot,
        /// A number that grows with each preview of the claim.
        number: u64,
        /// The body, its format byte first.
        body: Vec<u8>,
    },
    /// Nothing: the end is there (D3164).
    Ping,
    /// The end closes the connection, and why.
    Closing(ClosingReason),
    /// The first frame each end sends on a place connection, and again when its name or port changed (D3202).
    DeviceHello(DeviceHello),
    /// The tag of every document the end has, all of them each time (D3187).
    Tags(Vec<DocumentTag>),
    /// The end offers a document, or offers it again after a short break under the same number.
    Offer(Offer),
    /// The answer of the other's person to an offer; sent again when the offer comes again.
    OfferAnswer(OfferAnswer),
    /// The offer no longer stands: from the end that made it, or in answer to an answer that came too late. Of an answer
    /// and a withdrawal that cross, the withdrawal counts.
    OfferWithdrawn(OfferId),
    /// Which document an accepted offer is.
    OfferedDocument(OfferedDocument),
    /// The people records and key slots the end has (D3203): sent before its first have, and again to ask anew.
    PeopleHave(PeopleHave),
    /// People records and key slots, as their store keeps them: what the other lacks, before any step, and then each new
    /// one.
    People(PeopleBytes),
    /// The records of openings, as their store keeps them, each before the first step and before the first lock entry of its opening
    /// (D3274).
    Openings(Vec<SealedOpening>),
}

/// What a frame read holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Received {
    /// A message this build takes in.
    Message(Message),
    /// A kind this version does not know, by its byte, as a later minor version may add: passed over (D3160).
    Unknown(u8),
}

/// Why bytes that came cannot be taken in: the connection closes with the reason of the same name (D3163).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireError {
    /// More than a limit allows.
    Limit,
    /// No message of this version.
    Malformed,
    /// A preamble of another version.
    Version,
}

/// A sealed step on the wire: its id in the clear, and its bytes as stored (D3160).
#[derive(Serialize, Deserialize)]
struct WireSealed {
    id: Dot,
    bytes: Vec<u8>,
}

/// A presence on the wire.
#[derive(Serialize, Deserialize)]
struct WirePresence {
    opening: OpeningId,
    number: u64,
    body: Vec<u8>,
}

/// A preview on the wire.
#[derive(Serialize, Deserialize)]
struct WirePreview {
    claim: Dot,
    number: u64,
    body: Vec<u8>,
}

/// A have on the wire.
#[derive(Serialize, Deserialize)]
struct WireHave {
    steps: VersionVector,
    locks: VersionVector,
}

/// Lock entries on the wire, each sealed as a step is, and the floor in catch-up (D3167).
#[derive(Serialize, Deserialize)]
struct WireLocks {
    entries: Vec<WireSealed>,
    floor: Option<Vec<u8>>,
}

/// An acknowledgement on the wire (D3167).
#[derive(Serialize, Deserialize)]
struct WireAcknowledgement {
    replica: [u8; 8],
    steps: VersionVector,
    locks: VersionVector,
}

/// `message` as one frame: its length, its kind's byte, then its body.
///
/// # Panics
///
/// Never for a message of this build: its steps are refused where they would be made above 4 MiB (D3163), far
/// below the 4 GiB a frame's length can name.
#[must_use]
pub fn encode(message: &Message) -> Vec<u8> {
    let (kind, body) = match message {
        Message::Hello(hello) => (Kind::Hello, to_body(hello)),
        Message::Have(have) => (
            Kind::Have,
            to_body(&WireHave {
                steps: have.steps.clone(),
                locks: have.locks.clone(),
            }),
        ),
        Message::Steps(steps) => (Kind::Steps, to_body(&to_wire(steps))),
        Message::Locks(locks) => (
            Kind::Locks,
            to_body(&WireLocks {
                entries: locks
                    .entries
                    .iter()
                    .map(|entry| WireSealed {
                        id: entry.id,
                        bytes: entry.bytes.clone(),
                    })
                    .collect(),
                floor: locks.floor.clone(),
            }),
        ),
        Message::CaughtUp => (Kind::CaughtUp, Vec::new()),
        Message::Acknowledgement(acknowledgement) => (
            Kind::Acknowledgement,
            to_body(&WireAcknowledgement {
                replica: acknowledgement.replica,
                steps: acknowledgement.steps.clone(),
                locks: acknowledgement.locks.clone(),
            }),
        ),
        Message::Presence { opening, number, body } => (
            Kind::Presence,
            to_body(&WirePresence {
                opening: *opening,
                number: *number,
                body: body.clone(),
            }),
        ),
        Message::Preview { claim, number, body } => (
            Kind::Preview,
            to_body(&WirePreview {
                claim: *claim,
                number: *number,
                body: body.clone(),
            }),
        ),
        Message::Ping => (Kind::Ping, Vec::new()),
        Message::Closing(reason) => (Kind::Closing, vec![reason.byte()]),
        Message::DeviceHello(hello) => (Kind::DeviceHello, to_body(hello)),
        Message::Tags(tags) => (Kind::Tags, to_body(tags)),
        Message::Offer(offer) => (Kind::Offer, to_body(offer)),
        Message::OfferAnswer(answer) => (Kind::OfferAnswer, to_body(answer)),
        Message::OfferWithdrawn(offer) => (Kind::OfferWithdrawn, to_body(offer)),
        Message::OfferedDocument(offered) => (Kind::OfferedDocument, offered.to_body()),
        Message::PeopleHave(have) => (Kind::PeopleHave, to_body(have)),
        Message::People(people) => (Kind::People, to_body(people)),
        Message::Openings(records) => {
            let records = records.iter().map(|record| (record.id, &record.bytes));
            (Kind::Openings, to_body(&records.collect::<Vec<_>>()))
        }
    };
    #[expect(
        clippy::expect_used,
        reason = "a frame of this build is never 4 GiB, as said under Panics"
    )]
    let length = u32::try_from(body.len() + 1).expect("a frame fits its length");
    let mut frame = Vec::with_capacity(LENGTH + 1 + body.len());
    frame.extend_from_slice(&length.to_be_bytes());
    frame.push(kind as u8);
    frame.extend_from_slice(&body);
    frame
}

fn to_wire(steps: &[SealedStep]) -> Vec<WireSealed> {
    steps
        .iter()
        .map(|step| WireSealed {
            id: step.id,
            bytes: step.bytes.clone(),
        })
        .collect()
}

fn to_body(value: &impl Serialize) -> Vec<u8> {
    #[expect(
        clippy::expect_used,
        reason = "postcard writes these types to a growing vector without failing"
    )]
    postcard::to_allocvec(value).expect("the peer protocol's types always encode")
}

/// The message of kind `kind` that `body` holds.
fn decode(kind: u8, body: &[u8]) -> Result<Received, WireError> {
    let Some(known) = Kind::of_byte(kind) else {
        return Ok(Received::Unknown(kind));
    };
    let message = match known {
        Kind::DeviceHello => Message::DeviceHello(DeviceHello::of_body(body)?),
        Kind::Tags => Message::Tags(from_body(body)?),
        Kind::Offer => Message::Offer(Offer::of_body(body)?),
        Kind::OfferAnswer => Message::OfferAnswer(from_body(body)?),
        Kind::OfferWithdrawn => Message::OfferWithdrawn(from_body(body)?),
        Kind::OfferedDocument => Message::OfferedDocument(OfferedDocument::of_body(body)?),
        Kind::PeopleHave => Message::PeopleHave(from_body(body)?),
        Kind::People => Message::People(from_body(body)?),
        Kind::Openings => Message::Openings(openings(body)?),
        Kind::Hello => Message::Hello(from_body(body)?),
        Kind::Have => {
            let have: WireHave = from_body(body)?;
            Message::Have(Have {
                steps: have.steps,
                locks: have.locks,
            })
        }
        Kind::Steps => Message::Steps(steps(body)?),
        Kind::Locks => Message::Locks(locks(body)?),
        Kind::CaughtUp => empty(body, Message::CaughtUp)?,
        Kind::Acknowledgement => {
            let acknowledgement: WireAcknowledgement = from_body(body)?;
            Message::Acknowledgement(Acknowledgement {
                replica: acknowledgement.replica,
                steps: acknowledgement.steps,
                locks: acknowledgement.locks,
            })
        }
        Kind::Ping => empty(body, Message::Ping)?,
        Kind::Closing => match body {
            &[byte] => Message::Closing(ClosingReason::of_byte(byte)),
            _ => return Err(WireError::Malformed),
        },
        Kind::Presence => {
            let presence: WirePresence = from_body(body)?;
            Message::Presence {
                opening: presence.opening,
                number: presence.number,
                body: presence.body,
            }
        }
        Kind::Preview => {
            let preview: WirePreview = from_body(body)?;
            Message::Preview {
                claim: preview.claim,
                number: preview.number,
                body: preview.body,
            }
        }
    };
    Ok(Received::Message(message))
}

fn steps(body: &[u8]) -> Result<Vec<SealedStep>, WireError> {
    let steps: Vec<WireSealed> = from_body(body)?;
    if steps.iter().any(|step| step.bytes.len() > SEALED_LIMIT) {
        return Err(WireError::Limit);
    }
    Ok(steps
        .into_iter()
        .map(|step| SealedStep {
            id: step.id,
            bytes: step.bytes,
        })
        .collect())
}

/// The records of openings a frame holds: few and small, as each names one user and a few people records.
fn openings(body: &[u8]) -> Result<Vec<SealedOpening>, WireError> {
    let records: Vec<(OpeningId, Vec<u8>)> = from_body(body)?;
    if records.len() > OPENINGS_LIMIT || records.iter().any(|(_, bytes)| bytes.len() > OPENING_LIMIT) {
        return Err(WireError::Limit);
    }
    let records = records.into_iter().map(|(id, bytes)| SealedOpening { id, bytes });
    Ok(records.collect())
}

/// The lock entries a frame holds: each at most as large as a sealed step may be (D3163).
fn locks(body: &[u8]) -> Result<LockEntries, WireError> {
    let locks: WireLocks = from_body(body)?;
    if locks.entries.iter().any(|entry| entry.bytes.len() > SEALED_LIMIT) {
        return Err(WireError::Limit);
    }
    Ok(LockEntries {
        entries: locks
            .entries
            .into_iter()
            .map(|entry| SealedLock {
                id: entry.id,
                bytes: entry.bytes,
            })
            .collect(),
        floor: locks.floor,
    })
}

fn empty(body: &[u8], message: Message) -> Result<Message, WireError> {
    if body.is_empty() {
        Ok(message)
    } else {
        Err(WireError::Malformed)
    }
}

/// The value `body` holds, all of it.
fn from_body<T: DeserializeOwned>(body: &[u8]) -> Result<T, WireError> {
    match postcard::take_from_bytes::<T>(body) {
        Ok((value, [])) => Ok(value),
        _ => Err(WireError::Malformed),
    }
}

#[cfg(test)]
mod random_bytes;
#[cfg(test)]
mod tests;
