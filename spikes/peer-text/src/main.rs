//! # peer-text: a learning spike
//!
//! Peer-to-peer text editing with character ids, after Matthew Weidner's paper
//! "Text Editing with Character IDs: Collaboration Made Simple" (library: Articulated).
//!
//! Every running copy of this program is a *peer*: it keeps the whole document and its
//! whole history, listens for other peers, and connects to the ones you name. There is no
//! central server. Run three of them in three terminals and type in all of them at once.
//!
//! The files, in reading order:
//!
//! * `id_list.rs`: the list of characters with permanent ids (the algorithm itself);
//! * `tree.rs`:    the B+ tree the id list keeps its runs in;
//! * `replica.rs`: one device's copy: ops, history, version vector, waiting room;
//! * `lock.rs`:    line locks shared between peers, and lock sessions;
//! * `net.rs`:     TCP connections and the two messages peers exchange;
//! * `ui.rs`:      the terminal editor, which ties everything together;
//! * `main.rs`:    this file: reads the command line and starts it all.

// `mod x;` tells the compiler that the file `src/x.rs` is part of the program.
mod id_list;
mod lock;
mod net;
mod replica;
mod tree;
mod ui;

use std::process::exit;
use std::sync::mpsc::channel;

const USAGE: &str = "\
peer-text: peer-to-peer text editing with character ids

usage: peer-text --port PORT [--name NAME] [--peer HOST:PORT]...

  --port PORT       the port this peer listens on, e.g. 7001
  --name NAME       your name, shown to the others (default: anon)
  --peer HOST:PORT  another peer to keep connecting to; repeat for several

example, in three terminals:
  peer-text --name Ana --port 7001 --peer 127.0.0.1:7002 --peer 127.0.0.1:7003
  peer-text --name Ben --port 7002 --peer 127.0.0.1:7001 --peer 127.0.0.1:7003
  peer-text --name Cem --port 7003 --peer 127.0.0.1:7001 --peer 127.0.0.1:7002

keys: type to write · arrows, Home, End · Backspace, Delete
      Ctrl-L lock/release the text around you · Ctrl-O go offline/online
      Ctrl-T show the runs · Ctrl-B forget others' locks · Ctrl-Q quit";

/// What the command line asked for.
struct Options {
    name: String,
    port: u16,
    peers: Vec<String>,
}

/// Read the command line by hand (no library), so every step is visible.
fn parse_options() -> Result<Options, String> {
    let mut name = "anon".to_string();
    let mut port: Option<u16> = None;
    let mut peers = Vec::new();

    let mut args = std::env::args().skip(1); // skip the program's own name
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--name" => name = args.next().ok_or("--name needs a value")?,
            "--port" => {
                let value = args.next().ok_or("--port needs a value")?;
                port = Some(value.parse().map_err(|_| format!("not a port: {value}"))?);
            }
            "--peer" => peers.push(args.next().ok_or("--peer needs HOST:PORT")?),
            "-h" | "--help" => {
                println!("{USAGE}");
                exit(0);
            }
            other => return Err(format!("unknown option: {other}")),
        }
    }
    let port = port.ok_or("--port is required")?;
    Ok(Options { name, port, peers })
}

fn main() {
    let options = match parse_options() {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{message}\n\n{USAGE}");
            exit(2);
        }
    };

    // The channel: network threads send into `sender`, the editor reads from `receiver`.
    let (sender, receiver) = channel();
    let net = match net::Net::start(options.port, options.peers, sender) {
        Ok(net) => net,
        Err(error) => {
            eprintln!("cannot listen on port {}: {error}", options.port);
            exit(1);
        }
    };

    let replica = replica::Replica::new(&options.name);
    let editor = ui::Editor::new(replica, net, options.port);
    if let Err(error) = editor.run(receiver) {
        eprintln!("terminal error: {error}");
        exit(1);
    }
}
