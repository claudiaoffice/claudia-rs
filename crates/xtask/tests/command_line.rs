//! The program as people run it: `cargo xtask <task>`.

use std::process::Command;

#[expect(
    clippy::unwrap_used,
    reason = "a test helper: a program that cannot start fails the test"
)]
fn xtask(task: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_xtask")).arg(task).output().unwrap()
}

#[test]
fn checks_the_decision_log_of_this_checkout_and_says_so() {
    let output = xtask("decisions");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "passed  decision log\n");
}

#[test]
fn fails_on_a_task_that_does_not_exist_and_says_which_there_are() {
    let output = xtask("gates");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).starts_with("usage: cargo xtask gate"));
}

#[test]
fn writes_the_protocol_schema_the_rust_types_say() {
    let output = xtask("protocol");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
    assert!(String::from_utf8_lossy(&output.stdout).contains("protocol-4.schema.json"));
}
