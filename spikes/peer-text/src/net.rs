//! # The network: peers talking over TCP
//!
//! Every peer is both a "server" and a "client", as in the sketch: it listens on a port
//! for others, and it keeps trying to connect to the addresses given with `--peer`.
//!
//! ## The protocol
//!
//! Messages are JSON, one message per line. Two kinds are about the document:
//!
//! * `Hello`: sent first on every new connection. It says who we are and carries our
//!   version vector ("how far I have each device's ops").
//! * `Ops`: a list of ops. Sent (1) in answer to a hello, with exactly what the other side
//!   lacks, and (2) whenever someone types, or passes on what they just received.
//!
//! Three more are about locks: `Lock`, `Unlock` and `Preview` (see `lock.rs`).
//!
//! ## Threads
//!
//! Waiting for the network "blocks": the program stops until data arrives. So the waiting
//! happens on separate threads, and everything they learn is put into a **channel**, a
//! thread-safe queue. The main thread (the editor, `ui.rs`) is the only one that touches
//! the document; it takes events out of the channel when it has time. That way the
//! document never needs a lock.
//!
//! ```text
//!   acceptor thread ──┐
//!   dialer thread(s) ─┼──> channel ──> main thread (document + screen)
//!   reader thread(s) ─┘
//! ```

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::lock::Lock;
use crate::replica::{Op, VersionVector};

/// A message on the wire. `#[serde(tag = "type")]` writes the variant name into a field
/// called "type", so a hello looks like `{"type":"Hello","replica":"3fa9c1",...}`.
///
/// `Hello` and `Ops` are about the document. `Lock`, `Unlock` and `Preview` (new in
/// version 2) are about who is editing where right now: they are passed on like ops, but
/// they are not part of the history.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Message {
    Hello {
        replica: String,
        author: String,
        have: VersionVector,
    },
    Ops {
        ops: Vec<Op>,
    },
    /// "This device now holds this lock."
    Lock {
        lock: Lock,
    },
    /// "This device released its lock."
    Unlock {
        replica: String,
    },
    /// "This is how the line I have locked looks right now" (live typing, not history).
    /// `seq` grows with every preview of a device. Previews reach a peer by several paths
    /// (directly, and passed on by others), so an older one can arrive after a newer one;
    /// the receiver keeps only the highest `seq`.
    Preview {
        replica: String,
        seq: u64,
        text: String,
    },
}

/// A number for each connection, so the main thread can tell them apart.
pub type ConnId = u64;

/// What the network threads tell the main thread.
pub enum NetEvent {
    /// A new connection is open. `writer` is our end for sending to it.
    Connected { conn: ConnId, writer: TcpStream },
    /// A message arrived on a connection.
    Received { conn: ConnId, message: Message },
    /// The connection is gone (the other side quit, went offline, or the line broke).
    Closed { conn: ConnId },
}

/// Settings shared by all network threads.
///
/// `Arc` ("atomically reference counted") lets several threads own the same value;
/// `AtomicBool` and `AtomicU64` are a bool and a number that threads can change safely
/// without a lock.
#[derive(Clone)]
pub struct Net {
    /// When `true`, we pretend to be offline: no connecting, no accepting.
    pub offline: Arc<AtomicBool>,
    next_conn: Arc<AtomicU64>,
    events: Sender<NetEvent>,
}

impl Net {
    /// Start listening on `port` and keep dialing `peers`. Returns at once; the work goes on
    /// in background threads.
    pub fn start(port: u16, peers: Vec<String>, events: Sender<NetEvent>) -> std::io::Result<Net> {
        let net = Net {
            offline: Arc::new(AtomicBool::new(false)),
            next_conn: Arc::new(AtomicU64::new(1)),
            events,
        };

        // 0.0.0.0 = every network interface: other machines on the LAN can connect too.
        let listener = TcpListener::bind(("0.0.0.0", port))?;
        let acceptor = net.clone();
        // `thread::spawn` runs the closure on a new thread. `move` hands the closure
        // ownership of what it uses (`listener`, `acceptor`).
        thread::spawn(move || {
            // `flatten()` skips failed connection attempts and keeps the good ones.
            for stream in listener.incoming().flatten() {
                if acceptor.offline.load(Ordering::SeqCst) {
                    // Offline: hang up right away.
                    let _ = stream.shutdown(Shutdown::Both);
                } else {
                    acceptor.register(stream, None);
                }
            }
        });

        for address in peers {
            let dialer = net.clone();
            thread::spawn(move || dialer.keep_dialing(address));
        }
        Ok(net)
    }

    /// Try every second to be connected to `address`, for as long as the program runs.
    fn keep_dialing(&self, address: String) {
        // Set to `true` while a connection we dialed is alive; the reader thread sets it
        // back to `false` when that connection closes, and then we dial again.
        let connected = Arc::new(AtomicBool::new(false));
        loop {
            let online = !self.offline.load(Ordering::SeqCst);
            if online && !connected.load(Ordering::SeqCst) {
                if let Ok(stream) = TcpStream::connect(&address) {
                    connected.store(true, Ordering::SeqCst);
                    self.register(stream, Some(connected.clone()));
                }
            }
            thread::sleep(Duration::from_secs(1));
        }
    }

    /// Hand a fresh connection to the main thread and start a reader thread for it.
    ///
    /// Two peers that both list each other end up with two connections between them.
    /// That is harmless: every op arrives twice and the second copy is ignored.
    fn register(&self, stream: TcpStream, dialed: Option<Arc<AtomicBool>>) {
        let conn = self.next_conn.fetch_add(1, Ordering::SeqCst);
        // A TCP stream can be cloned into two handles: one to read, one to write.
        let Ok(writer) = stream.try_clone() else {
            return;
        };
        let _ = stream.set_nodelay(true); // send small messages at once, don't batch them
        if self
            .events
            .send(NetEvent::Connected { conn, writer })
            .is_err()
        {
            return; // the main thread is gone: the program is quitting
        }

        let events = self.events.clone();
        thread::spawn(move || {
            let reader = BufReader::new(stream);
            // `lines()` blocks until a whole line has arrived, or the connection ends.
            for line in reader.lines() {
                let Ok(line) = line else { break };
                // A line that is not a valid message is skipped, not fatal.
                if let Ok(message) = serde_json::from_str::<Message>(&line) {
                    if events.send(NetEvent::Received { conn, message }).is_err() {
                        return;
                    }
                }
            }
            let _ = events.send(NetEvent::Closed { conn });
            if let Some(flag) = dialed {
                flag.store(false, Ordering::SeqCst); // let the dialer try again
            }
        });
    }
}

/// The main thread's view of its open connections.
#[derive(Default)]
pub struct Connections {
    writers: HashMap<ConnId, TcpStream>,
    /// The name of the person at the other end, once their hello arrived.
    pub names: HashMap<ConnId, String>,
}

impl Connections {
    pub fn add(&mut self, conn: ConnId, writer: TcpStream) {
        self.writers.insert(conn, writer);
    }

    pub fn remove(&mut self, conn: ConnId) {
        self.writers.remove(&conn);
        self.names.remove(&conn);
    }

    pub fn count(&self) -> usize {
        self.writers.len()
    }

    /// Send one message to one connection. A connection that fails is dropped.
    pub fn send(&mut self, conn: ConnId, message: &Message) {
        let mut line = serde_json::to_string(message).expect("messages always serialize");
        line.push('\n');
        let failed = match self.writers.get_mut(&conn) {
            Some(writer) => writer.write_all(line.as_bytes()).is_err(),
            None => false,
        };
        if failed {
            self.remove(conn);
        }
    }

    /// Send a message to every connection except `except` (the one it came from).
    pub fn broadcast(&mut self, message: &Message, except: Option<ConnId>) {
        // Collect the ids first: we cannot change `writers` while iterating over it.
        let targets: Vec<ConnId> = self
            .writers
            .keys()
            .copied()
            .filter(|c| Some(*c) != except)
            .collect();
        for conn in targets {
            self.send(conn, message);
        }
    }

    /// Going offline: hang up everywhere. The reader threads then end by themselves.
    pub fn close_all(&mut self) {
        for writer in self.writers.values() {
            let _ = writer.shutdown(Shutdown::Both);
        }
        self.writers.clear();
        self.names.clear();
    }
}
