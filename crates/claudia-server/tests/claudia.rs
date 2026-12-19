//! The binary `claudia`, started as a person starts it.

mod common;

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};

use common::Scratch;

/// `claudia` on the data folder `data`, at `port`.
fn claudia(data: &std::path::Path, port: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_claudia"));
    command
        .arg("--data")
        .arg(data)
        .args(["--port", port, "--listen", "127.0.0.1:0"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    command
}

/// A running program, killed when dropped.
struct Running(Child);

impl Running {
    /// Stops the program as Ctrl-C does and says how it ended. Unix only: Windows cannot send another program a
    /// Ctrl-C; a unit test of `program` covers the stop there.
    #[cfg(unix)]
    #[expect(
        clippy::unwrap_used,
        reason = "a helper of the tests, where a panic is the failure wanted"
    )]
    fn interrupt(mut self) -> std::process::ExitStatus {
        Command::new("kill")
            .args(["-INT", &self.0.id().to_string()])
            .status()
            .unwrap();
        self.0.wait().unwrap()
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn claudia_says_where_it_listens_and_a_second_one_on_its_data_folder_is_refused() {
    let scratch = Scratch::new("claudia-twice");
    let mut first = Running(claudia(scratch.path(), "0").spawn().unwrap());
    let mut lines = BufReader::new(first.0.stderr.take().unwrap()).lines();
    let listening = lines.next().unwrap().unwrap();
    assert!(
        listening.contains("listening") && listening.contains("127.0.0.1:"),
        "{listening}"
    );
    // The browser's first, then the other devices' (D3160).
    let for_devices = lines.next().unwrap().unwrap();
    assert!(
        for_devices.contains("listening for devices") && for_devices.contains("127.0.0.1:"),
        "{for_devices}"
    );

    let second = claudia(scratch.path(), "0").output().unwrap();
    assert!(!second.status.success());
    let said = String::from_utf8(second.stderr).unwrap();
    assert!(said.contains("another claudia program uses this data folder"), "{said}");
    #[cfg(unix)]
    assert!(first.interrupt().success());
}

#[test]
fn claudia_says_when_its_port_is_taken() {
    let scratch = Scratch::new("claudia-port");
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port().to_string();
    let output = claudia(scratch.path(), &port).output().unwrap();
    assert!(!output.status.success());
    let said = String::from_utf8(output.stderr).unwrap();
    assert!(said.contains(&format!("cannot serve at 127.0.0.1:{port}")), "{said}");
}

#[test]
fn claudia_without_a_data_folder_says_what_is_missing() {
    let output = Command::new(env!("CARGO_BIN_EXE_claudia")).output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8(output.stderr).unwrap().contains("--data"));
}
