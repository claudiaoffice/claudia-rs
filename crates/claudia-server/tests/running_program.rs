//! The program inside another one, as a desktop client runs it (D3321): started, asked, stopped, without a runtime of the
//! caller's.

mod common;

use std::future::Future;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};

use clap::Parser;
use claudia_server::Error;
use claudia_server::program::{CommandLine, DataFolder, RunningProgram};
use common::Scratch;

/// Wakes the thread that waits in [`wait_for`].
struct Unpark(std::thread::Thread);

impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

/// Runs `future` as GTK's main loop does: with nothing of tokio around it.
fn wait_for<T>(future: impl Future<Output = T>) -> T {
    let waker = Waker::from(Arc::new(Unpark(std::thread::current())));
    let mut future = std::pin::pin!(future);
    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut Context::from_waker(&waker)) {
            return output;
        }
        std::thread::park();
    }
}

/// The command line for the data folder `scratch`, on free ports of this computer only.
fn line(scratch: &Scratch) -> CommandLine {
    let data = scratch.path().to_str().unwrap_or_default();
    CommandLine::parse_from(["claudia", "--data", data, "--port", "0", "--listen", "127.0.0.1:0"])
}

/// What the program at `address` answers to a GET of `path`.
#[expect(
    clippy::unwrap_used,
    reason = "a helper of the tests, where a panic is the failure wanted"
)]
fn get(address: SocketAddr, path: &str) -> String {
    let mut stream = TcpStream::connect(address).unwrap();
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    response
}

#[test]
fn it_answers_at_its_address_and_lets_go_of_everything_when_stopped() {
    let scratch = Scratch::new("running-stopped");
    let running = wait_for(RunningProgram::start(line(&scratch))).unwrap();
    let address = running.address();
    assert!(get(address, "/api/docs").starts_with("HTTP/1.1 200"));
    assert_eq!(running.data_folder(), scratch.path());
    let stopper = running.stopper();
    stopper.clone().stop();
    wait_for(running.ended()).unwrap();
    assert!(TcpStream::connect(address).is_err());
    assert!(DataFolder::lock(scratch.path()).is_ok(), "the folder is free again");
}

/// Waiting for the end does not bring it about: a client waits for it from the start.
#[test]
fn it_runs_on_while_its_end_is_waited_for() {
    let scratch = Scratch::new("running-on");
    let running = wait_for(RunningProgram::start(line(&scratch))).unwrap();
    let address = running.address();
    let mut ended = std::pin::pin!(running.ended());
    let mut context = Context::from_waker(Waker::noop());
    assert!(ended.as_mut().poll(&mut context).is_pending());
    assert!(get(address, "/api/docs").starts_with("HTTP/1.1 200"));
    assert!(ended.as_mut().poll(&mut context).is_pending());
}

#[test]
fn a_second_one_on_the_same_folder_is_refused_and_the_first_goes_on() {
    let scratch = Scratch::new("running-twice");
    let first = wait_for(RunningProgram::start(line(&scratch))).unwrap();
    let refused = wait_for(RunningProgram::start(line(&scratch)));
    assert!(matches!(refused, Err(Error::Locked { .. })), "{refused:?}");
    assert!(get(first.address(), "/api/docs").starts_with("HTTP/1.1 200"));
}

#[test]
fn a_port_that_is_taken_is_said() {
    let scratch = Scratch::new("running-port");
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let mut line = line(&scratch);
    line.port = taken.local_addr().unwrap().port();
    let refused = wait_for(RunningProgram::start(line));
    assert!(matches!(refused, Err(Error::Bind { .. })), "{refused:?}");
}

/// Documents that cannot be read are found once it runs: it ends by itself and says why.
#[test]
fn it_says_why_it_ended_by_itself() {
    let scratch = Scratch::new("running-ended");
    std::fs::create_dir_all(scratch.path()).unwrap();
    std::fs::write(scratch.path().join("documents"), "").unwrap();
    let running = wait_for(RunningProgram::start(line(&scratch))).unwrap();
    let ended = wait_for(running.ended());
    assert!(matches!(ended, Err(Error::Io { .. })), "{ended:?}");
}
