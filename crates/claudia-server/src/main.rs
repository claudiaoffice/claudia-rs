//! The binary `claudia`: reads the command line and runs the program, which is the library's.

use std::process::ExitCode;

use clap::Parser;
use claudia_server::program::{self, CommandLine};

fn main() -> ExitCode {
    match program::run(CommandLine::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tell(&error);
            ExitCode::FAILURE
        }
    }
}

/// Tells the person who started the program why it stopped.
#[expect(
    clippy::print_stderr,
    reason = "the program could not start or stopped; the person who started it reads why on the standard error"
)]
fn tell(error: &claudia_server::Error) {
    eprintln!("claudia: {error}");
}
