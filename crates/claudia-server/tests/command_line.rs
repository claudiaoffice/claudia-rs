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
    assert_eq!(line.devices, Vec::<String>::new());
    assert_eq!(line.listen, "127.0.0.1:8766".parse().unwrap());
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
        "--device",
        "192.0.2.7:8765",
        "--device",
        "ben.local:8765",
        "--listen",
        "0.0.0.0:9001",
        "--web",
        "web/.output/public",
        "--debug",
    ])
    .unwrap();
    assert_eq!(line.data, Some(PathBuf::from("here")));
    assert_eq!(line.listen, "0.0.0.0:9001".parse().unwrap());
    assert_eq!(line.port, 9000);
    assert_eq!(line.author_name.as_deref(), Some("Ann"));
    assert_eq!(line.devices, ["192.0.2.7:8765", "ben.local:8765"]);
    assert_eq!(line.web, Some(PathBuf::from("web/.output/public")));
    assert!(line.debug);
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
