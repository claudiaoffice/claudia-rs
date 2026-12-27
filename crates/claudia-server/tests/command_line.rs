//! The command line of `claudia`.

use std::path::PathBuf;

use clap::Parser;
use claudia_server::program::CommandLine;

#[test]
fn nothing_must_be_given() {
    let line = CommandLine::try_parse_from(["claudia"]).unwrap();
    assert_eq!(line.data, None);
    assert_eq!(line.port, 8765);
    assert_eq!(line.author_name, None);
    assert_eq!(line.listen, None);
    assert_eq!(line.web, None);
    assert!(!line.debug);
}

#[test]
fn every_option_is_read() {
    let line = CommandLine::try_parse_from([
        "claudia",
        "--data",
        "here",
        "--port",
        "9000",
        "--author-name",
        "Ann",
        "--listen",
        "0.0.0.0:9001",
        "--web",
        "web/.output/public",
        "--debug",
    ])
    .unwrap();
    assert_eq!(line.data, Some(PathBuf::from("here")));
    assert_eq!(line.listen, "0.0.0.0:9001".parse().ok());
    assert_eq!(line.port, 9000);
    assert_eq!(line.author_name.as_deref(), Some("Ann"));
    assert_eq!(line.web, Some(PathBuf::from("web/.output/public")));
    assert!(line.debug);
}

/// Places take its place (D3212).
#[test]
fn no_device_is_named_on_the_command_line() {
    assert!(CommandLine::try_parse_from(["claudia", "--device", "192.0.2.7:8765"]).is_err());
}

/// The debug route answers with the documents' content, so it never serves the default folder's.
#[test]
fn the_debug_route_is_refused_without_a_data_folder() {
    assert!(CommandLine::try_parse_from(["claudia", "--debug"]).is_err());
}

#[test]
fn the_clock_runs_true_unless_the_debug_route_sets_it_off() {
    let line = CommandLine::try_parse_from(["claudia", "--data", "here"]).unwrap();
    assert_eq!(line.debug_clock_offset, 0);
    let line =
        CommandLine::try_parse_from(["claudia", "--data", "here", "--debug", "--debug-clock-offset", "-30"]).unwrap();
    assert_eq!(line.debug_clock_offset, -30);
    assert!(CommandLine::try_parse_from(["claudia", "--data", "here", "--debug-clock-offset", "30"]).is_err());
}
