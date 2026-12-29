//! The start of a connection (D3160, D3161, D3187, D3202): TLS, which proves who the other end is; the preambles; then the
//! first frames, which say what it is for: hellos, which name a document by tags, or device hellos.

use std::net::SocketAddr;
use std::sync::PoisonError;

use claudia_core::storage::{STEP_FORMAT, Store};
use claudia_encrypt::{ConnectionSecret, SecureConnection};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::mpsc;
use tokio::time::Instant;

use super::{Side, send};
use crate::Error;
use crate::connection::link::{Ended, Incoming};
use crate::connection::network_bytes::NetworkBytes;
use crate::connection::place_connection::{self, own_hello};
use crate::connection::securing::{Refused, as_dialler, as_listener};
use crate::connection::this_end::ThisEnd;
use crate::connection::wire::{
    ClosingReason, ConnectionEnd, DeviceHello, DeviceId, DocumentNaming, HELLO_FRAME_LIMIT, Hello, Message, Received,
    encode, preamble,
};
use crate::documents::{ConnectionSender, ProgramRunId};
use crate::places::Reached;
use crate::program::DocumentId;

/// What the first frames settled.
pub(super) enum FirstFrames {
    /// The connection carries a document.
    Document(DocumentMet),
    /// It is a place connection.
    Place(place_connection::Opened),
}

/// The hellos of a connection that carries a document.
pub(super) struct DocumentMet {
    /// The document host of the document.
    pub(super) host: ConnectionSender,
    /// The document.
    pub(super) document: DocumentId,
    /// The place at the other end.
    pub(super) device: DeviceId,
    /// This end's program run id, as 8 bytes.
    pub(super) ours: [u8; 8],
    /// The other end's program run id, as 8 bytes.
    pub(super) theirs: [u8; 8],
}

/// The other end of a connection, as TLS and the network tell of it.
pub(super) struct OtherEnd {
    /// The device it proved to be.
    pub(super) device: DeviceId,
    /// Where it is.
    pub(super) address: SocketAddr,
    /// What both ends have, and nobody else.
    pub(super) secret: ConnectionSecret,
    /// When its hello must have come.
    pub(super) hello_until: Instant,
}

/// Secures the connection on `bytes` to the other end at `address`, as `side` (D3187). One pushed out by others in their hello
/// before it is secure ends without a word: there is nothing yet to say it on.
pub(super) async fn secured<C, S>(
    bytes: NetworkBytes<C>,
    address: SocketAddr,
    this: &ThisEnd<S>,
    side: &mut Side,
) -> Result<SecureConnection<NetworkBytes<C>>, Ended>
where
    C: AsyncRead + AsyncWrite + Unpin,
{
    let key = this.places.key();
    let secured = match side {
        Side::Dialler { .. } | Side::PlaceDialler { .. } => as_dialler(bytes, key).await,
        Side::Listener { in_hello } => tokio::select! {
            secured = as_listener(bytes, key) => secured,
            () = in_hello.has_to_go() => return Err(Ended::Closed(ClosingReason::Limit)),
        },
    };
    secured.map_err(|refused| {
        match (refused, side) {
            (Refused::KeyNotProved, Side::PlaceDialler { reached }) => {
                this.places.key_not_proved(reached, address.ip());
            }
            (Refused::Older, _) => say_older(this),
            _ => {}
        }
        refused.into()
    })
}

/// Says in the log that a device was refused as its claudia is older, once a minute at most: anybody can connect, and fill it.
/// The connection's span names its address.
fn say_older<S>(this: &ThisEnd<S>) {
    let mut older = this.older.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(count) = older.one_more(Instant::now()) {
        tracing::warn!(
            count,
            "a device with an older claudia was refused, as it does not encrypt what it sends: it needs this version too"
        );
    }
}

/// The first frame of the other end.
enum First {
    Document(Hello),
    Device(DeviceHello),
}

/// Sends this end's preamble and first frame and reads the other's (D3160, D3161). The dialler waits for the listener's
/// preamble before it says what it wants, so that it names no document to another version.
pub(super) async fn hellos<R, S>(
    incoming: &mut Incoming<R>,
    queue: &mpsc::Sender<Vec<u8>>,
    this: &ThisEnd<S>,
    other: &OtherEnd,
    side: Side,
) -> Result<FirstFrames, Ended>
where
    R: AsyncRead + Unpin,
    S: Store + Send + 'static,
    S::Error: Send + Sync + 'static,
{
    send(queue, preamble()).await?;
    match side {
        Side::Dialler { document, device } => {
            if other.device != device {
                return Err(Ended::Closed(ClosingReason::NoPlace));
            }
            incoming.preamble().await?;
            let naming = DocumentNaming::new(ConnectionEnd::Dialler, other.secret);
            let hello = own_document_hello(this, document, &naming)?;
            send(queue, encode(&Message::Hello(hello))).await?;
            let First::Document(theirs) = first_frame(incoming).await? else {
                return Err(Ended::Closed(ClosingReason::Malformed));
            };
            if theirs.document != naming.theirs(document) {
                return Err(Ended::Closed(ClosingReason::Malformed));
            }
            met(this, document, device, &theirs).map(FirstFrames::Document)
        }
        Side::PlaceDialler { reached } => {
            incoming.preamble().await?;
            let naming = DocumentNaming::new(ConnectionEnd::Dialler, other.secret);
            send(queue, encode(&own_hello(this))).await?;
            let First::Device(hello) = first_frame(incoming).await? else {
                return Err(Ended::Closed(ClosingReason::Malformed));
            };
            Ok(FirstFrames::Place(place_connection::Opened {
                device: other.device,
                address: other.address,
                hello,
                reached,
                naming,
                in_hello: None,
            }))
        }
        Side::Listener { mut in_hello } => tokio::select! {
            answered = answer(incoming, queue, this, other) => answered.map(|first| match first {
                FirstFrames::Place(opened) => FirstFrames::Place(place_connection::Opened {
                    in_hello: Some(in_hello),
                    ..opened
                }),
                document @ FirstFrames::Document(_) => document,
            }),
            () = in_hello.has_to_go() => Err(Ended::Closed(ClosingReason::Limit)),
        },
    }
}

/// As the listener: reads what the `other` end wants, and answers a hello for a document.
async fn answer<R, S>(
    incoming: &mut Incoming<R>,
    queue: &mpsc::Sender<Vec<u8>>,
    this: &ThisEnd<S>,
    other: &OtherEnd,
) -> Result<FirstFrames, Ended>
where
    R: AsyncRead + Unpin,
    S: Store + Send + 'static,
    S::Error: Send + Sync + 'static,
{
    incoming.preamble().await?;
    let naming = DocumentNaming::new(ConnectionEnd::Listener, other.secret);
    let theirs = match first_frame(incoming).await? {
        First::Document(theirs) => theirs,
        First::Device(hello) => {
            return Ok(FirstFrames::Place(place_connection::Opened {
                device: other.device,
                address: other.address,
                hello,
                reached: Reached::ItDialled,
                naming,
                in_hello: None,
            }));
        }
    };
    // A stranger is told the same whether the document is here or not (D3187).
    let document = (this.places.is_place(other.device))
        .then(|| {
            this.documents
                .find(|document| naming.theirs(document) == theirs.document)
        })
        .flatten()
        .ok_or(Ended::Closed(ClosingReason::NotHere))?;
    let hello = own_document_hello(this, document, &naming);
    let met = met(this, document, other.device, &theirs);
    if !matches!(
        met,
        Err(Ended::Closed(ClosingReason::NotHere | ClosingReason::Stopping))
    ) {
        send(queue, encode(&Message::Hello(hello?))).await?;
    }
    met.map(FirstFrames::Document)
}

/// The other end's first frame, pings before it passed over.
async fn first_frame<R: AsyncRead + Unpin>(incoming: &mut Incoming<R>) -> Result<First, Ended> {
    loop {
        match incoming.next_within(HELLO_FRAME_LIMIT).await? {
            Received::Message(Message::Hello(hello)) => return Ok(First::Document(hello)),
            Received::Message(Message::DeviceHello(hello)) => return Ok(First::Device(hello)),
            // The listener's writer pings while it waits for the dialler's hello (D3164, D3165).
            Received::Message(Message::Ping) => {}
            Received::Message(Message::Closing(reason)) => return Err(Ended::ClosedByOther(reason)),
            _ => return Err(Ended::Closed(ClosingReason::Malformed)),
        }
    }
}

/// The document host of `document`, for the other end, `device`, that said `theirs`.
fn met<S>(this: &ThisEnd<S>, document: DocumentId, device: DeviceId, theirs: &Hello) -> Result<DocumentMet, Ended>
where
    S: Store + Send + 'static,
    S::Error: Send + Sync + 'static,
{
    let host = this.documents.connect(document).map_err(|error| {
        Ended::Closed(match error {
            // Dialled again at once, as when the document host ends.
            Error::Stopping | Error::FileChanging => ClosingReason::Stopping,
            _ => ClosingReason::NotHere,
        })
    })?;
    let ours = program_run(this, document)?;
    if theirs.program_run == ours {
        return Err(Ended::Closed(ClosingReason::ReachedItself));
    }
    // Every step here is of the one format this build writes (D3052).
    if !theirs.step_formats.contains(&STEP_FORMAT) {
        return Err(Ended::Closed(ClosingReason::StepFormat));
    }
    Ok(DocumentMet {
        host,
        document,
        device,
        ours,
        theirs: theirs.program_run,
    })
}

/// This device's program run id for `document`.
fn program_run<S>(this: &ThisEnd<S>, document: DocumentId) -> Result<[u8; 8], Ended>
where
    S: Store + Send + 'static,
    S::Error: Send + Sync + 'static,
{
    // Fails only when the system gives no random numbers.
    let run = this.documents.program_run_id(document);
    run.map(ProgramRunId::to_bytes)
        .map_err(|_| Ended::Closed(ClosingReason::NotHere))
}

/// This end's hello for `document`, named as `naming` says.
fn own_document_hello<S>(this: &ThisEnd<S>, document: DocumentId, naming: &DocumentNaming) -> Result<Hello, Ended>
where
    S: Store + Send + 'static,
    S::Error: Send + Sync + 'static,
{
    Ok(Hello {
        document: naming.ours(document),
        program_run: program_run(this, document)?,
        step_formats: vec![STEP_FORMAT],
    })
}
