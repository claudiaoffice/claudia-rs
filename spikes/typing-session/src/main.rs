//! A spike for Taiga #1050: one device, one window, typing through the kernel's lock session with provisional ids.
//!
//! `cargo run --release -- [--port 7050] [--idle-ms 1500] [--longest-ms 60000] [--latency-ms 0] [--radius 3]`,
//! then open http://127.0.0.1:7050/ in a browser. See README.md for what to look for.

mod host;

use std::collections::VecDeque;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::Value;
use tungstenite::{Message, WebSocket};

use host::Host;

const PAGE: &str = include_str!("../static/index.html");

struct Options {
    port: u16,
    idle: u64,
    longest: u64,
    latency: Duration,
    radius: usize,
}

fn options() -> Options {
    let mut options = Options { port: 7050, idle: 1500, longest: 60_000, latency: Duration::ZERO, radius: 3 };
    let args: Vec<String> = std::env::args().skip(1).collect();
    for pair in args.chunks(2) {
        let value = pair.get(1).map(String::as_str).unwrap_or_default();
        let number = || value.parse::<u64>().unwrap_or_else(|_| panic!("{} needs a number", pair[0]));
        match pair[0].as_str() {
            "--port" => options.port = u16::try_from(number()).expect("a port"),
            "--idle-ms" => options.idle = number(),
            "--longest-ms" => options.longest = number(),
            "--latency-ms" => options.latency = Duration::from_millis(number()),
            "--radius" => options.radius = usize::try_from(number()).expect("a radius"),
            other => panic!("unknown option {other}"),
        }
    }
    options
}

fn main() -> std::io::Result<()> {
    let options = options();
    let listener = TcpListener::bind(("127.0.0.1", options.port))?;
    println!(
        "typing-session: open http://127.0.0.1:{}/  (idle {} ms, longest {} ms, latency {} ms each way, radius {} words)",
        options.port,
        options.idle,
        options.longest,
        options.latency.as_millis(),
        options.radius
    );
    let started = Instant::now();
    let host = Arc::new(Mutex::new(Host::new(options.idle, options.longest, options.radius)));
    let latency = options.latency;
    for stream in listener.incoming() {
        let stream = stream?;
        let host = Arc::clone(&host);
        // A thread per connection: a browser opens sockets it sends nothing on for a while.
        std::thread::spawn(move || {
            let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
            if is_websocket(&stream) {
                match tungstenite::accept(stream) {
                    Ok(socket) => serve(socket, &host, started, latency),
                    Err(error) => eprintln!("handshake failed: {error}"),
                }
            } else {
                page(stream);
            }
        });
    }
    Ok(())
}

/// Whether the request waiting on `stream` asks for `/ws`; it is only peeked at, so the handshake can read it.
fn is_websocket(stream: &TcpStream) -> bool {
    let mut buffer = [0u8; 16];
    let mut seen = 0;
    for _ in 0..50 {
        seen = stream.peek(&mut buffer).unwrap_or(0);
        if seen >= 7 || seen == 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    buffer[..seen].starts_with(b"GET /ws")
}

/// Answers any other request with the page.
fn page(mut stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
    let mut request = [0u8; 4096];
    let read = stream.read(&mut request).unwrap_or(0);
    let found = request[..read].starts_with(b"GET / ") || request[..read].starts_with(b"GET /?");
    let (status, body) = if found { ("200 OK", PAGE) } else { ("404 Not Found", "") };
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body.as_bytes());
}

/// One window, until it closes. Every message waits `latency` on its way in and on its way out, in order, which is how
/// the spike makes a keystroke be on its way while the idle release happens. One window at a time: a second one
/// ends the first one's session when it connects.
fn serve(mut socket: WebSocket<TcpStream>, host: &Mutex<Host>, started: Instant, latency: Duration) {
    let host = || host.lock().expect("the host did not panic");
    let _ = socket.get_ref().set_read_timeout(Some(Duration::from_millis(5)));
    let now = || u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let mut inbox: VecDeque<(Instant, Value)> = VecDeque::new();
    let mut outbox: VecDeque<(Instant, Value)> = VecDeque::new();
    for message in host().connect(now(), u64::try_from(latency.as_millis()).unwrap_or(u64::MAX)) {
        outbox.push_back((Instant::now() + latency, message));
    }
    loop {
        match socket.read() {
            Ok(Message::Text(text)) => match serde_json::from_str(text.as_str()) {
                Ok(value) => inbox.push_back((Instant::now() + latency, value)),
                Err(error) => eprintln!("not JSON: {error}"),
            },
            Ok(Message::Close(_)) => break,
            Ok(_) => {}
            Err(tungstenite::Error::Io(error)) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(_) => break,
        }
        while inbox.front().is_some_and(|(due, _)| *due <= Instant::now()) {
            let (_, request) = inbox.pop_front().expect("a request");
            for message in host().request(now(), &request) {
                outbox.push_back((Instant::now() + latency, message));
            }
        }
        for message in host().tick(now()) {
            outbox.push_back((Instant::now() + latency, message));
        }
        while outbox.front().is_some_and(|(due, _)| *due <= Instant::now()) {
            let (_, message) = outbox.pop_front().expect("a message");
            if socket.send(Message::text(message.to_string())).is_err() {
                host().disconnect(now());
                return;
            }
        }
    }
    host().disconnect(now());
    println!("the window closed");
}
