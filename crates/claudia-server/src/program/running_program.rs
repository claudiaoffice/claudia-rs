//! The program running inside another one (D3321): the core on threads of its own, beside the main loop of a desktop client,
//! or beside the binary `claudia`, which waits for Ctrl-C. Logging, signals and where the web build lies are the caller's.

use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};

use tokio::net::TcpListener;
use tokio::sync::{oneshot, watch};

use super::{CommandLine, Program, open_files};
use crate::Error;

/// A program that listens, on threads of its own. It stops cleanly once [`ProgramStop::stop`] is called, or once this and every
/// [`ProgramStop`] of it are dropped.
#[derive(Debug)]
pub struct RunningProgram {
    address: SocketAddr,
    data_folder: PathBuf,
    stop: ProgramStop,
    ended: oneshot::Receiver<Result<(), Error>>,
}

/// Stops a [`RunningProgram`], from any thread.
#[derive(Debug, Clone)]
pub struct ProgramStop(watch::Sender<bool>);

impl ProgramStop {
    /// Asks the program to stop: every document is closed cleanly, and then [`RunningProgram::ended`] completes. Returns at
    /// once.
    pub fn stop(&self) {
        self.0.send_replace(true);
    }
}

impl RunningProgram {
    /// Starts the program `line` describes and completes once it listens on 127.0.0.1 at the port given. Needs no runtime of
    /// the caller's, so that a desktop client can wait for it in its main loop.
    ///
    /// # Errors
    ///
    /// As [`Program::start`]; when a port cannot be taken, or the system gives no thread or runtime.
    pub async fn start(line: CommandLine) -> Result<Self, Error> {
        let (stop, stopped) = watch::channel(false);
        let (say_started, started) = oneshot::channel();
        let (say_ended, ended) = oneshot::channel();
        std::thread::Builder::new()
            .name("claudia-core".to_owned())
            .spawn(move || {
                // Only the one who waits for the end can be gone; the program has ended all the same.
                let _ = match Listening::start(line) {
                    Ok(listening) => {
                        let _ = say_started.send(Ok((listening.address, listening.data_folder())));
                        say_ended.send(listening.serve(stopped))
                    }
                    Err(error) => {
                        let _ = say_started.send(Err(error));
                        Ok(())
                    }
                };
            })
            .map_err(Error::Serve)?;
        let (address, data_folder) = started.await.unwrap_or_else(|_| Err(broke_down()))?;
        Ok(Self {
            address,
            data_folder,
            stop: ProgramStop(stop),
            ended,
        })
    }

    /// Where it serves the web build and the windows' `WebSocket`s.
    #[must_use]
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// Its data folder, where a desktop client keeps what belongs to it beside the device's own.
    #[must_use]
    pub fn data_folder(&self) -> &Path {
        &self.data_folder
    }

    /// What stops it, to be kept by whoever decides about that.
    #[must_use]
    pub fn stopper(&self) -> ProgramStop {
        self.stop.clone()
    }

    /// Completes once the program has ended and let go of its folders and ports: after a stop, or by itself.
    ///
    /// # Errors
    ///
    /// Why it ended by itself: as [`Program::serve`], or because it broke down.
    pub async fn ended(self) -> Result<(), Error> {
        // `self.stop` lives until the end is known: dropping it would stop the program.
        self.ended.await.unwrap_or_else(|_| Err(broke_down()))
    }
}

/// The program's thread is gone without a word: it panicked, which the log tells more of.
fn broke_down() -> Error {
    Error::Serve(std::io::Error::other("claudia broke down"))
}

/// A started program with its runtime and its listeners.
struct Listening {
    program: Program,
    runtime: tokio::runtime::Runtime,
    address: SocketAddr,
    listener: TcpListener,
    devices: Option<TcpListener>,
}

impl Listening {
    fn start(line: CommandLine) -> Result<Self, Error> {
        let port = line.port;
        let mut program = Program::start(line)?;
        program.open_files = open_files::raise();
        let runtime = tokio::runtime::Runtime::new().map_err(Error::Serve)?;
        let (address, listener) = runtime.block_on(bind(SocketAddr::from((Ipv4Addr::LOCALHOST, port))))?;
        tracing::info!(%address, "listening");
        let devices = if let Some(address) = program.listen() {
            // Said after the browser's (D3160).
            let (address, listener) = runtime.block_on(bind(address))?;
            tracing::info!(%address, "listening for devices");
            Some(listener)
        } else {
            tracing::info!("not listening for devices: the settings file turns it off");
            None
        };
        program.log_folders();
        Ok(Self {
            program,
            runtime,
            address,
            listener,
            devices,
        })
    }

    fn data_folder(&self) -> PathBuf {
        self.program.data().path().to_path_buf()
    }

    /// Serves until `stopped` says so, or nobody is left who could. The runtime and everything it holds is gone when this
    /// returns.
    fn serve(self, mut stopped: watch::Receiver<bool>) -> Result<(), Error> {
        let shutdown = async move {
            // An error means that every sender is gone.
            let _ = stopped.wait_for(|stop| *stop).await;
        };
        self.runtime
            .block_on(self.program.serve_with_devices(self.listener, self.devices, shutdown))
    }
}

/// A listener at `address`, and the address it got.
async fn bind(address: SocketAddr) -> Result<(SocketAddr, TcpListener), Error> {
    let listener = TcpListener::bind(address)
        .await
        .map_err(|source| Error::Bind { address, source })?;
    Ok((listener.local_addr().map_err(Error::Serve)?, listener))
}
