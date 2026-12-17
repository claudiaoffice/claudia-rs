//! The binary `claudia`, started as a person starts it.

mod common;

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};

use common::Scratch;

/// `claudia` on the data folder `data`, at any free port.
fn claudia(data: &std::path::Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_claudia"));
    command
        .arg("--data")
        .arg(data)
        .args(["--port", "0"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    command
}

/// A running program, killed when dropped.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn claudia_says_where_it_listens_and_a_second_one_on_its_data_folder_is_refused() {
    let scratch = Scratch::new("claudia-twice");
    let mut first = Running(claudia(scratch.path()).spawn().unwrap());
    let mut lines = BufReader::new(first.0.stderr.take().unwrap()).lines();
    let listening = lines.next().unwrap().unwrap();
    assert!(
        listening.contains("listening") && listening.contains("127.0.0.1:"),
        "{listening}"
    );

    let second = claudia(scratch.path()).output().unwrap();
    assert!(!second.status.success());
    let said = String::from_utf8(second.stderr).unwrap();
    assert!(said.contains("another claudia program uses this data folder"), "{said}");
}

#[test]
fn claudia_without_a_data_folder_says_what_is_missing() {
    let output = Command::new(env!("CARGO_BIN_EXE_claudia")).output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8(output.stderr).unwrap().contains("--data"));
}
