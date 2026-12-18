//! The program itself (D3080): its command line, its data folder and the files it keeps there, starting and
//! stopping.

mod command_line;
mod data_folder;
mod document_folder;
mod durable;
mod random;
mod settings;
mod versioned;

use std::future::Future;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;

use tokio::net::TcpListener;

pub use command_line::CommandLine;
pub use data_folder::DataFolder;
pub use document_folder::DocumentFolder;
pub use settings::Settings;

use crate::Error;

/// The id of one run of the program: random, drawn at start and never kept, so that a connection's hello can tell
/// that a program reached itself, or that two devices dialled each other at once (D3083), and nothing can be
/// followed from one run to the next. Not logged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunId(u64);

impl RunId {
    /// The run id as 8 bytes, the most significant first, for the connections' hello (Taiga #1058).
    #[must_use]
    pub const fn to_bytes(self) -> [u8; 8] {
        self.0.to_be_bytes()
    }
}

/// A started program: its data folder locked, its settings read, its run id drawn.
#[derive(Debug)]
pub struct Program {
    data: DataFolder,
    run: RunId,
    author_name: String,
    devices: Vec<String>,
    web: Option<PathBuf>,
}

impl Program {
    /// Starts the program `line` describes: locks its data folder and reads its settings, and draws its run id.
    ///
    /// # Errors
    ///
    /// As [`DataFolder::lock`], or when the system gives no random numbers.
    pub fn start(line: CommandLine) -> Result<Self, Error> {
        let data = DataFolder::lock(line.data)?;
        let author_name = line
            .author_name
            .unwrap_or_else(|| data.settings().author_name().to_owned());
        Ok(Self {
            data,
            run: RunId(random::draw()?),
            author_name,
            devices: line.devices,
            web: line.web,
        })
    }

    /// The data folder, locked for this program.
    #[must_use]
    pub fn data(&self) -> &DataFolder {
        &self.data
    }

    /// This run's id.
    #[must_use]
    pub fn run_id(&self) -> RunId {
        self.run
    }

    /// The author's name: the command line's, else the settings file's. Never log it (coding standards §6).
    #[must_use]
    pub fn author_name(&self) -> &str {
        &self.author_name
    }

    /// The addresses of the other devices to connect to, as the command line gave them (Taiga #1059).
    #[must_use]
    pub fn devices(&self) -> &[String] {
        &self.devices
    }

    /// Serves the web build and the documents' `WebSocket`s on `listener` until `shutdown` completes.
    ///
    /// # Errors
    ///
    /// When serving fails.
    pub async fn serve(
        self,
        listener: TcpListener,
        shutdown: impl Future<Output = ()> + Send + 'static,
    ) -> Result<(), Error> {
        let router = crate::web::router(self.web.as_deref());
        axum::serve(listener, router)
            .with_graceful_shutdown(shutdown)
            .await
            .map_err(Error::Serve)
    }
}

/// Runs the program `line` describes until it is interrupted (Ctrl-C): starts it, logs to the standard error, and
/// serves on 127.0.0.1 at the port given.
///
/// # Errors
///
/// As [`Program::start`]; when the port cannot be taken, or serving fails.
pub fn run(line: CommandLine) -> Result<(), Error> {
    log_to_standard_error();
    run_until(line, interrupted)
}

/// Runs the program `line` describes until the future `shutdown` makes completes; `shutdown` is called before the
/// program says it listens, so that a stop from then on ends it cleanly.
fn run_until(line: CommandLine, shutdown: fn() -> std::io::Result<Stop>) -> Result<(), Error> {
    let port = line.port;
    let program = Program::start(line)?;
    let runtime = tokio::runtime::Runtime::new().map_err(Error::Serve)?;
    runtime.block_on(async move {
        let shutdown = shutdown().map_err(Error::Serve)?;
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let listener = TcpListener::bind(address)
            .await
            .map_err(|source| Error::Bind { address, source })?;
        let address = listener.local_addr().map_err(Error::Serve)?;
        tracing::info!(%address, "listening");
        program.serve(listener, shutdown).await
    })
}

/// Sends the logs to the standard error, from level info up, coloured only on a terminal.
fn log_to_standard_error() {
    use std::io::IsTerminal;
    // Fails only when logs go somewhere already; they then stay there.
    let _ = tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(std::io::stderr().is_terminal())
        .with_max_level(tracing::Level::INFO)
        .try_init();
}

/// What stops the program when it completes. One type, so that the code that serves is one function, the same in the
/// tests and in the program.
type Stop = std::pin::Pin<Box<dyn Future<Output = ()> + Send>>;

/// Completes at the first Ctrl-C (SIGINT), whose handler is in place when this returns.
#[cfg(unix)]
fn interrupted() -> std::io::Result<Stop> {
    let mut signal = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())?;
    Ok(Box::pin(async move {
        signal.recv().await;
    }))
}

/// Completes at the first Ctrl-C, whose handler is in place when this returns.
#[cfg(windows)]
fn interrupted() -> std::io::Result<Stop> {
    let mut signal = tokio::signal::windows::ctrl_c()?;
    Ok(Box::pin(async move {
        signal.recv().await;
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Serving ends cleanly once the stop comes: in the process, where Windows cannot send the binary a Ctrl-C.
    #[test]
    fn the_program_serves_until_it_is_stopped() {
        let data = std::env::temp_dir().join(format!("claudia-server-run-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let line = CommandLine {
            data: data.clone(),
            port: 0,
            author_name: None,
            devices: Vec::new(),
            web: None,
        };
        let stopped = run_until(line, || Ok(Box::pin(std::future::ready(()))));
        let _ = std::fs::remove_dir_all(&data);
        assert!(stopped.is_ok());
    }

    /// The handler of Ctrl-C can be put in place, on every system. It stays in this test's process, which nextest
    /// runs alone.
    #[test]
    fn a_ctrl_c_handler_can_be_put_in_place() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async { assert!(interrupted().is_ok()) });
    }

    #[test]
    fn a_stop_that_cannot_be_set_up_is_said() {
        let data = std::env::temp_dir().join(format!("claudia-server-no-stop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let line = CommandLine {
            data: data.clone(),
            port: 0,
            author_name: None,
            devices: Vec::new(),
            web: None,
        };
        let refused = run_until(line, || Err(std::io::Error::other("no signals")));
        let _ = std::fs::remove_dir_all(&data);
        assert!(matches!(refused, Err(Error::Serve(_))));
    }
}
