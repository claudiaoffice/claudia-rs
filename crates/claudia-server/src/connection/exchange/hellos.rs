//! The start of a connection that carries a document (D3160, D3161, D3202): the preambles, then the hellos, which name the
//! document by tags.

use claudia_core::storage::{STEP_FORMAT, Store};
use tokio::io::AsyncRead;
use tokio::sync::mpsc;

use super::{Side, send};
use crate::Error;
use crate::connection::link::{Ended, Incoming};
use crate::connection::wire::{
    ClosingReason, ConnectionEnd, DeviceId, DocumentNaming, HELLO_FRAME_LIMIT, Hello, Message, Received, encode,
    preamble,
};
use crate::documents::{ConnectionSender, Documents};
use crate::program::DocumentId;

/// Sends this end's preamble and hello and reads the other's (D3160, D3161): the document host of the document the
/// hellos name. The dialler waits for the listener's preamble before it says its hello, as the tag that names the document
/// is made from the random bytes of both (D3202).
pub(super) async fn hellos<R, S>(
    incoming: &mut Incoming<R>,
    queue: &mpsc::Sender<Vec<u8>>,
    documents: &Documents<S>,
    side: Side,
    device: DeviceId,
) -> Result<Met, Ended>
where
    R: AsyncRead + Unpin,
    S: Store + Send + 'static,
    S::Error: Send + Sync + 'static,
{
    // A listener's room among those in their hello is given back as this returns, however it returns (D3186).
    let (dialled, _in_hello) = match side {
        Side::Dialler { document } => (Some(document), None),
        Side::Listener { in_hello } => (None, Some(in_hello)),
    };
    // Fails only when the system gives no random numbers.
    let ours = claudia_encrypt::random::bytes().map_err(|_| Ended::Broken)?;
    send(queue, preamble(&ours)).await?;
    let end = match dialled {
        Some(_) => ConnectionEnd::Dialler,
        None => ConnectionEnd::Listener,
    };
    let naming = DocumentNaming::new(end, &ours, &incoming.preamble().await?);
    let hello = |document| hello(documents, document, device, &naming);
    if let Some(document) = dialled {
        let ours = hello(DocumentId::of_creating_step(document))?;
        send(queue, encode(&Message::Hello(ours))).await?;
    }
    let theirs = other_hello(incoming).await?;
    let document = match dialled.map(DocumentId::of_creating_step) {
        Some(document) if theirs.document != naming.theirs(document) => {
            return Err(Ended::Closed(ClosingReason::Malformed));
        }
        Some(document) => document,
        None => documents
            .find(|document| naming.theirs(document) == theirs.document)
            .ok_or(Ended::Closed(ClosingReason::NotHere))?,
    };
    let host = documents.connect(document).map_err(|error| {
        Ended::Closed(match error {
            // Dialled again at once, as when the document host ends.
            Error::Stopping | Error::FileChanging => ClosingReason::Stopping,
            _ => ClosingReason::NotHere,
        })
    })?;
    let ours = hello(document)?;
    if dialled.is_none() {
        send(queue, encode(&Message::Hello(ours.clone()))).await?;
    }
    if theirs.program_run == ours.program_run {
        return Err(Ended::Closed(ClosingReason::ReachedItself));
    }
    // Every step here is of the one format this build writes (D3052).
    if !theirs.step_formats.contains(&STEP_FORMAT) {
        return Err(Ended::Closed(ClosingReason::StepFormat));
    }
    Ok(Met {
        host,
        document,
        ours: ours.program_run,
        theirs: theirs.program_run,
    })
}

/// The other end's hello, pings before it passed over.
async fn other_hello<R: AsyncRead + Unpin>(incoming: &mut Incoming<R>) -> Result<Hello, Ended> {
    loop {
        match incoming.next_within(HELLO_FRAME_LIMIT).await? {
            Received::Message(Message::Hello(hello)) => return Ok(hello),
            // The listener's writer pings while it waits for the dialler's hello (D3164, D3165).
            Received::Message(Message::Ping) => {}
            Received::Message(Message::Closing(reason)) => return Err(Ended::ClosedByOther(reason)),
            // A place connection: until Taiga #1216 keeps places, no device is one.
            Received::Message(Message::DeviceHello(_)) => return Err(Ended::Closed(ClosingReason::NoPlace)),
            _ => return Err(Ended::Closed(ClosingReason::Malformed)),
        }
    }
}

/// What the hellos settled.
pub(super) struct Met {
    /// The document host of the document.
    pub(super) host: ConnectionSender,
    /// The document.
    pub(super) document: DocumentId,
    /// This end's program run id, as 8 bytes.
    pub(super) ours: [u8; 8],
    /// The other end's program run id, as 8 bytes.
    pub(super) theirs: [u8; 8],
}

/// This end's hello for `document`, as the device `device`, the document named as `naming` says.
fn hello<S: Store + Send + 'static>(
    documents: &Documents<S>,
    document: DocumentId,
    device: DeviceId,
    naming: &DocumentNaming,
) -> Result<Hello, Ended>
where
    S::Error: Send + Sync + 'static,
{
    // Fails only when the system gives no random numbers.
    let program_run = documents
        .program_run_id(document)
        .map_err(|_| Ended::Closed(ClosingReason::NotHere))?;
    Ok(Hello {
        device,
        document: naming.ours(document),
        program_run: program_run.to_bytes(),
        step_formats: vec![STEP_FORMAT],
    })
}
