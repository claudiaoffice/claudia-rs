//! The command line of `claudia`.

use std::net::SocketAddr;
use std::path::PathBuf;

use clap::Parser;

/// What `claudia` is started with.
/// No `Debug`: the author's name must reach no log (coding standards §6).
#[derive(Clone, Parser)]
#[command(
    name = "claudia",
    about = "claudia: one device, which keeps your documents and serves them to your browser"
)]
pub struct CommandLine {
    /// The data folder: the settings, and what belongs to this device alone, such as unfinished typing. One program at a
    /// time uses it. Without it, the system's folder for a program's data, such as ~/.local/share/claudia (D3096), and
    /// your documents are in the folder Claudia among your documents; with it, they are in the folder Claudia inside it.
    /// The settings file can name another working folder (D3222).
    #[arg(long, value_name = "FOLDER")]
    pub data: Option<PathBuf>,
    /// The port on 127.0.0.1 to serve the web build and the windows' `WebSocket`s at; 0 takes any free one.
    #[arg(long, default_value_t = 8765)]
    pub port: u16,
    /// The author's name, shown to the others in presence, instead of the one in the settings file. A
    /// document created here has the name typed then instead (D3098). Never logged.
    #[arg(long, value_name = "NAME")]
    pub author_name: Option<String>,
    /// The address of another device to connect to, as host:port; may be given more than once. Each document is kept
    /// connected to each (D3161, D3164).
    #[arg(long = "device", value_name = "ADDRESS")]
    pub devices: Vec<String>,
    /// The address other devices connect to, as ip:port; port 0 takes any free one. Anyone who reaches it can read and
    /// change the documents, as no device proves who it is yet (D3160).
    #[arg(long, value_name = "ADDRESS", default_value = "127.0.0.1:8766")]
    pub listen: SocketAddr,
    /// The folder of the web build to serve at `/`. Without it, the web build of the checkout this program was built
    /// from (D3096).
    #[arg(long, value_name = "FOLDER")]
    pub web: Option<PathBuf>,
    /// Serves the debug route as well, which the end-to-end tests read each document's fingerprint from (Taiga
    /// #1049, D3101). It answers with the documents' content: never for a data folder of a person's own documents,
    /// so only with `--data`.
    #[arg(long, requires = "data")]
    pub debug: bool,
    /// Sets the wall clock of every document this many seconds ahead of the system's, or behind it when negative: for
    /// the end-to-end tests of devices whose clocks differ (D3185, Taiga #1064). Only with `--debug`.
    #[arg(
        long,
        value_name = "SECONDS",
        default_value_t = 0,
        allow_negative_numbers = true,
        requires = "debug"
    )]
    pub debug_clock_offset: i64,
    /// Stops as at Ctrl-C once the standard input closes as well: for a program that starts `claudia` and stops it,
    /// such as the end-to-end tests, on every system. Windows lets one program send another no Ctrl-C, and a test that
    /// is killed itself closes the input of the programs it started.
    #[arg(long)]
    pub until_input_closes: bool,
}
