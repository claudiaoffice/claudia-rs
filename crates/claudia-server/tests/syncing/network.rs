//! What somebody between two devices sees (Taiga #1229, D3187): a relay that records every byte, both ways.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinSet;

use crate::common::Scratch;
use crate::devices::{Author, Device};
use crate::steps::creating_step_of;

/// Somebody who records everything between a device and whoever dials it, until it is dropped.
struct Recorder {
    address: SocketAddr,
    recorded: Arc<Mutex<Vec<u8>>>,
    _relays: JoinSet<()>,
}

impl Recorder {
    async fn before(device: SocketAddr) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let recorded = Arc::new(Mutex::new(Vec::new()));
        let mut relays = JoinSet::new();
        let all = Arc::clone(&recorded);
        relays.spawn(async move {
            let mut ways = JoinSet::new();
            loop {
                let (from, _) = listener.accept().await.unwrap();
                let to = TcpStream::connect(device).await.unwrap();
                let ((from_read, from_write), (to_read, to_write)) = (from.into_split(), to.into_split());
                for (mut read, mut write) in [(from_read, to_write), (to_read, from_write)] {
                    // Each way by itself, so that no word is cut by what goes the other way.
                    let all = Arc::clone(&all);
                    ways.spawn(async move {
                        let (mut way, mut bytes) = (Vec::new(), [0; 4096]);
                        while let Ok(count @ 1..) = read.read(&mut bytes).await {
                            way.extend_from_slice(&bytes[..count]);
                            if write.write_all(&bytes[..count]).await.is_err() {
                                break;
                            }
                        }
                        all.lock().unwrap().extend(way);
                    });
                }
            }
        });
        Self {
            address,
            recorded,
            _relays: relays,
        }
    }

    /// All that went by, once `length` bytes of closed connections did.
    async fn recording(&self, length: usize) -> Vec<u8> {
        loop {
            let recorded = self.recorded.lock().unwrap().clone();
            if recorded.len() >= length {
                return recorded;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    }
}

/// Must not break: E18.9. The key risk of being connected: whoever sits between Ana's and Ben's laptops reads what they write,
/// what it is called, who they are and which document it is.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn must_not_break_who_records_the_network_reads_no_text_name_or_document_id() {
    let ana = Device::start("ana", &[], &[]).await;
    assert!(ana.places().rename_this_device("Ana's laptop"));
    let recorder = Recorder::before(ana.address()).await;
    // Ben's can't be reached, so that Ana's never dials it past the recorder.
    let mut ben = Device::open(Scratch::new("network-ben"), None, &[]);
    assert!(ben.places().rename_this_device("Ben's laptop"));
    let (thesis, file) = ben.create_called("Thesis on bees").await;
    ben.sends_to(thesis, recorder.address);
    let bens = Author::of(&creating_step_of(thesis, &file), 0x00be_e5be_e5be_e5be).types("Hello Ana", 3);
    ben.types_into(thesis, &bens).await;
    while !ana.documents().here().contains(&thesis) {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    ana.has_in(thesis, &bens).await;
    let ids = [ana.places().this_device().id, ben.places().this_device().id];
    ben.disconnect();
    drop(ana);
    let sent = recorder.recording(2_000).await;
    let creating = thesis.creating_step();
    let document = [
        postcard::to_allocvec(&creating).unwrap(),
        postcard::to_allocvec(&creating.opening).unwrap(),
        thesis.to_string().into_bytes(),
        thesis.access_key().bytes().to_vec(),
    ];
    let words = ["Hello Ana", "Thesis", "bees", "laptop"].map(|word| word.as_bytes().to_vec());
    let devices = ids.map(|id| id.0.to_vec());
    for told in document.iter().chain(&words).chain(&devices) {
        assert!(told.len() >= 4, "too short to tell from chance: {told:?}");
        let holds = sent.windows(told.len()).any(|window| window == told);
        assert!(!holds, "the recording holds {told:?}");
    }
}
