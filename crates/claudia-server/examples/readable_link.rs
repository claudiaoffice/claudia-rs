//! The part of the end-to-end tests' `FaultyLink` (Taiga #1064) that TLS made necessary (Taiga #1229): between two devices of a
//! test, whose keys it reads from their data folders, it hands the frames to the link in the clear, so that the link can drop,
//! hold back and delay them by kind. No device lets anybody do that who doesn't have both keys.
//!
//! `readable_link <data of the dialling device> <data of the dialled one> <address of the dialled one> <address of the link>`
//! prints two addresses: the one to dial in place of the device, and the one the link passes its frames on to. It ends once its
//! input is closed.
//!
//! The tags of documents (D3187) are others on each of the two secure connections. In the clear, a document is named by its
//! access key in place of a tag.

#![expect(clippy::print_stdout, reason = "the addresses are what it is started for")]

use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use claudia_encrypt::{AccessKey, ConnectionSecret, DeviceKey, PRIVATE_KEY, dial_securely, listen_securely};
use claudia_server::connection::wire::{ConnectionEnd, DocumentTag, FrameReader, Message, Received, encode, preamble};
use claudia_server::program::DocumentId;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, split};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;

type Failed = Box<dyn Error + Send + Sync>;

/// What one end said before it went is still passed on for this long.
const LAST_WORDS_WITHIN: Duration = Duration::from_millis(500);

/// The two devices, and where they and the link are.
struct Link {
    dialling: PathBuf,
    dialled: PathBuf,
    dialled_at: String,
    clear_at: String,
}

#[tokio::main]
async fn main() -> Result<(), Failed> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [dialling, dialled, dialled_at, clear_at] = arguments.as_slice() else {
        return Err("it takes two data folders and two addresses".into());
    };
    let link = Arc::new(Link {
        dialling: dialling.into(),
        dialled: dialled.into(),
        dialled_at: dialled_at.clone(),
        clear_at: clear_at.clone(),
    });
    std::thread::spawn(|| {
        let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
        std::process::exit(0);
    });
    let outer = TcpListener::bind("127.0.0.1:0").await?;
    let inner = TcpListener::bind("127.0.0.1:0").await?;
    println!("{} {}", outer.local_addr()?, inner.local_addr()?);
    loop {
        // One that fails is dropped, as by a network.
        tokio::select! {
            dialled = outer.accept() => drop(tokio::spawn(from_the_dialling_device(Arc::clone(&link), dialled?.0))),
            passed_on = inner.accept() => drop(tokio::spawn(to_the_dialled_device(Arc::clone(&link), passed_on?.0))),
        }
    }
}

/// The dialling device's connection, on which this program is the dialled one.
async fn from_the_dialling_device(link: Arc<Link>, device: TcpStream) -> Result<(), Failed> {
    // First, so that a link that is cut lets nothing through.
    let clear = TcpStream::connect(&link.clear_at).await?;
    device.set_nodelay(true)?;
    clear.set_nodelay(true)?;
    let secured = listen_securely(device, &key_of(&link.dialled)?).await?;
    let naming = Naming::new(&link, secured.secret, ConnectionEnd::Dialler);
    pass(secured.stream, clear, &naming).await
}

/// The connection to the dialled device, on which this program is the dialling one.
async fn to_the_dialled_device(link: Arc<Link>, clear: TcpStream) -> Result<(), Failed> {
    let device = TcpStream::connect(&link.dialled_at).await?;
    device.set_nodelay(true)?;
    clear.set_nodelay(true)?;
    let secured = dial_securely(device, &key_of(&link.dialling)?).await?;
    let naming = Naming::new(&link, secured.secret, ConnectionEnd::Listener);
    pass(secured.stream, clear, &naming).await
}

/// Passes the frames on both ways, until either end goes.
async fn pass<S: AsyncRead + AsyncWrite + Unpin>(device: S, clear: TcpStream, naming: &Naming) -> Result<(), Failed> {
    let (from_device, to_device) = split(device);
    let (from_clear, to_clear) = clear.into_split();
    let mut out = std::pin::pin!(copy(from_device, to_clear, |tag| naming.in_the_clear(tag)));
    let mut back = std::pin::pin!(copy(from_clear, to_device, |tag| naming.on_the_connection(tag)));
    tokio::select! {
        _ = &mut out => drop(timeout(LAST_WORDS_WITHIN, back).await),
        _ = &mut back => drop(timeout(LAST_WORDS_WITHIN, out).await),
    }
    Ok(())
}

/// Copies the preamble and the frames, each document named as `named` says.
async fn copy(
    mut from: impl AsyncRead + Unpin,
    mut to: impl AsyncWrite + Unpin,
    named: impl Fn(DocumentTag) -> DocumentTag,
) -> Result<(), Failed> {
    let (mut frames, mut bytes, mut began) = (FrameReader::default(), vec![0; 0x1_0000], false);
    loop {
        let count = from.read(&mut bytes).await?;
        if count == 0 {
            to.shutdown().await?;
            return Ok(());
        }
        frames.push(&bytes[..count]);
        if !began {
            began = frames.preamble().map_err(|_| "no preamble of this version")?;
            if !began {
                continue;
            }
            to.write_all(&preamble()).await?;
        }
        while let Some(received) = frames.frame().map_err(|_| "no frame of this version")? {
            let message = match received {
                Received::Message(Message::Hello(mut hello)) => {
                    hello.document = named(hello.document);
                    Message::Hello(hello)
                }
                Received::Message(Message::Tags(tags)) => Message::Tags(tags.into_iter().map(&named).collect()),
                Received::Message(message) => message,
                Received::Unknown(_) => return Err("a kind of another version".into()),
            };
            to.write_all(&encode(&message)).await?;
        }
        to.flush().await?;
    }
}

/// How documents are named on the secure connection to one of the devices.
struct Naming {
    /// Where the two devices keep a folder for each document they have.
    documents: [PathBuf; 2],
    secret: ConnectionSecret,
    /// The end that the device is.
    device: ConnectionEnd,
}

impl Naming {
    fn new(link: &Link, secret: ConnectionSecret, device: ConnectionEnd) -> Self {
        Self {
            documents: [&link.dialling, &link.dialled].map(|data| data.join("documents")),
            secret,
            device,
        }
    }

    /// The access key of the document the device named by `tag`; a tag of no document of the two stays one.
    fn in_the_clear(&self, tag: DocumentTag) -> DocumentTag {
        let folders = (self.documents.iter()).filter_map(|documents| std::fs::read_dir(documents).ok());
        let ids = folders.flatten().filter_map(|folder| {
            let id: DocumentId = folder.ok()?.file_name().to_str()?.parse().ok()?;
            Some(id.access_key())
        });
        let mut keys = ids.filter(|key| key.tag(&self.secret, self.device) == tag);
        keys.next().map_or(tag, |key| DocumentTag(*key.bytes()))
    }

    /// The tag that names the document of the access key `key` to the device.
    fn on_the_connection(&self, key: DocumentTag) -> DocumentTag {
        let other = match self.device {
            ConnectionEnd::Dialler => ConnectionEnd::Listener,
            ConnectionEnd::Listener => ConnectionEnd::Dialler,
        };
        AccessKey::new(key.0).tag(&self.secret, other)
    }
}

/// The key of the device whose data folder is `data`.
fn key_of(data: &Path) -> Result<DeviceKey, Failed> {
    let file: toml::Table = std::fs::read_to_string(data.join("device.toml"))?.parse()?;
    let digits = file.get("key").and_then(toml::Value::as_str).ok_or("no key")?;
    let mut key = [0; PRIVATE_KEY];
    for (byte, at) in key.iter_mut().zip((0..).step_by(2)) {
        *byte = u8::from_str_radix(digits.get(at..at + 2).ok_or("a key cut short")?, 16)?;
    }
    Ok(DeviceKey::of_private(&key)?)
}
