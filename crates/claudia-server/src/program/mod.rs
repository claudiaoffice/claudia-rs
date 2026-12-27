//! The program itself (D3080): its command line, its data folder and the files it keeps there, starting and
//! stopping.

mod command_line;
mod data_folder;
mod defaults;
mod document_folder;
mod document_id;
mod durable;
mod file_names;
mod open_files;
mod place;
pub(crate) mod random;
mod settings;
pub(crate) mod versioned;
mod working_folder;

use std::future::Future;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;

use tokio::net::TcpListener;
use tokio::sync::watch;

pub use command_line::CommandLine;
pub use data_folder::DataFolder;
pub(crate) use data_folder::NewDocument;
pub use document_folder::DocumentFolder;
pub(crate) use document_folder::LastEntries;
pub use document_id::DocumentId;
pub(crate) use document_id::DotText;
pub use place::{ApartBranch, AuthorPlace, OtherBranch, PlaceBranch};
pub use settings::Settings;
pub(crate) use working_folder::{FileInFolder, FileNow, FileOfDocument, LastHost, NotToOpen, SET_ASIDE};

use crate::Error;
use crate::connection::Connections;
use crate::documents::Documents;
use crate::host::WallClock;
use crate::places::{DEVICE_PORT, Places};
use crate::window::Windows;

/// Where a program listens for other devices when nobody says otherwise (D3212): at every IPv4 address of the computer. Not
/// IPv6, whose addresses are often reached from the whole internet, as long as no device proves who it is.
const LISTEN: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), DEVICE_PORT);

/// A started program: its data folder locked, its settings read.
#[derive(Debug)]
pub struct Program {
    documents: Arc<Documents>,
    author_name: String,
    places: Arc<Places>,
    /// Where other devices are to reach this one; `None` when they are not.
    listen: Option<SocketAddr>,
    web: Option<PathBuf>,
    debug: bool,
    /// How many files and connections it may have open; `None` when that is not known, or has no limit.
    open_files: Option<usize>,
}

impl Program {
    /// Starts the program `line` describes: locks its data folder, reads its settings, and locks its working folder:
    /// the settings' own, else the usual one (D3222), which is inside the data folder when the line names one, so that a
    /// trial never touches the person's own documents.
    ///
    /// # Errors
    ///
    /// [`Error::NoDataFolder`] when the line gives no data folder and the system has no place for one; otherwise as
    /// [`DataFolder::lock`].
    pub fn start(line: CommandLine) -> Result<Self, Error> {
        let mut data = match line.data {
            Some(folder) => DataFolder::lock(folder)?,
            None => DataFolder::lock_with(
                defaults::data_folder().ok_or(Error::NoDataFolder)?,
                defaults::working_folder(),
            )?,
        };
        // The name the command line gives goes to every document that has none of its own (D3098), whose presence
        // carries it to other devices (D3161).
        if let Some(name) = line.author_name {
            data.name_the_author(name);
        }
        let author_name = data.settings().author_name().to_owned();
        let places = Places::open(data.path())?;
        let by_itself = data.settings().listen().then_some(LISTEN);
        let documents = Documents::new(data).with_wall_clock(WallClock::set_off(line.debug_clock_offset));
        Ok(Self {
            places: Arc::new(places),
            documents: Arc::new(documents),
            author_name,
            listen: line.listen.or(by_itself),
            web: line.web,
            debug: line.debug,
            open_files: None,
        })
    }

    /// The data folder, locked for this program.
    #[must_use]
    pub fn data(&self) -> &DataFolder {
        self.documents.data()
    }

    /// The documents of the data folder, each served by its document host (D3081).
    #[must_use]
    pub fn documents(&self) -> &Documents {
        &self.documents
    }

    /// The author's name: the command line's, else the settings file's. Never log it (coding standards §6).
    #[must_use]
    pub fn author_name(&self) -> &str {
        &self.author_name
    }

    /// The places this device knows, and the offers.
    #[must_use]
    pub fn places(&self) -> &Arc<Places> {
        &self.places
    }

    /// The address other devices are to connect to: the command line's, else every address of this computer, unless the
    /// settings file turns it off (D3212).
    #[must_use]
    pub fn listen(&self) -> Option<SocketAddr> {
        self.listen
    }

    /// Opens every document of the data folder (D3091), then serves the web build and the documents' `WebSocket`s on
    /// `listener` until `shutdown` completes, and then stops every document host, each closing its store cleanly. No other
    /// device is connected.
    ///
    /// # Errors
    ///
    /// When the folder of the documents cannot be read, or serving fails; the document hosts are stopped then too.
    pub async fn serve(
        self,
        listener: TcpListener,
        shutdown: impl Future<Output = ()> + Send + 'static,
    ) -> Result<(), Error> {
        self.serve_connected(listener, OtherDevices::None, shutdown).await
    }

    /// As [`serve`](Self::serve), and connects this device to its places (D3212): dials them, and takes the connections
    /// others open on `devices`, if it is given.
    ///
    /// # Errors
    ///
    /// As [`serve`](Self::serve).
    pub async fn serve_with_devices(
        self,
        listener: TcpListener,
        devices: Option<TcpListener>,
        shutdown: impl Future<Output = ()> + Send + 'static,
    ) -> Result<(), Error> {
        self.serve_connected(listener, OtherDevices::Connected(devices), shutdown)
            .await
    }

    async fn serve_connected(
        self,
        listener: TcpListener,
        devices: OtherDevices,
        shutdown: impl Future<Output = ()> + Send + 'static,
    ) -> Result<(), Error> {
        let debug = self.debug.then(|| Arc::clone(&self.documents));
        // Set once `shutdown` completes: every window then closes itself with 1001, as the graceful shutdown does not
        // wait for a WebSocket once it is upgraded.
        let (stopping, stopped) = watch::channel(false);
        let windows = Windows::new(Arc::clone(&self.documents), stopped);
        let port = listener.local_addr().map_err(Error::Serve)?.port();
        let (documents, places) = (Arc::clone(&self.documents), Arc::clone(&self.places));
        let router = crate::web::router(self.web.as_deref(), documents, places, windows, debug, port);
        let shutdown = async move {
            shutdown.await;
            stopping.send_replace(true);
        };
        let started = self.documents.open_all().and_then(|()| match devices {
            OtherDevices::None => Ok(None),
            OtherDevices::Connected(devices) => {
                let caps = self.documents.data().settings().listener_caps();
                // Half is for the documents, the windows and what this device dials.
                let caps = self.open_files.map_or(caps, |files| caps.within(files / 2));
                let (documents, places) = (Arc::clone(&self.documents), Arc::clone(&self.places));
                Connections::start(documents, places, devices, caps).map(Some)
            }
        });
        let (served, connections) = match started {
            Ok(connections) => {
                let serving = axum::serve(listener, router).with_graceful_shutdown(shutdown);
                let mut serving = std::pin::pin!(serving.into_future());
                let served = tokio::select! {
                    served = &mut serving => served,
                    // Ends only with the documents, which are stopped below.
                    () = self.documents.follow_files() => serving.await,
                };
                (served.map_err(Error::Serve), connections)
            }
            Err(error) => (Err(error), None),
        };
        // The document hosts first, so that each connection closes saying the program stops; then the diallers.
        self.documents.stop().await;
        drop(connections);
        served
    }
}

/// Whether a program connects to other devices.
enum OtherDevices {
    /// To none, and none connects to it.
    None,
    /// To its places, and others open connections on this listener, if there is one.
    Connected(Option<TcpListener>),
}

/// Runs the program `line` describes until it is interrupted (Ctrl-C): starts it, logs to the standard error, and
/// serves on 127.0.0.1 at the port given.
///
/// # Errors
///
/// As [`Program::start`]; when the port cannot be taken, or serving fails.
pub fn run(mut line: CommandLine) -> Result<(), Error> {
    log_to_standard_error();
    line.web = line.web.or_else(defaults::web_build);
    if line.until_input_closes {
        run_until(line, interrupted_or_input_closed)
    } else {
        run_until(line, interrupted)
    }
}

/// Runs the program `line` describes until the future `shutdown` makes completes; `shutdown` is called before the
/// program says it listens, so that a stop from then on ends it cleanly.
fn run_until(line: CommandLine, shutdown: fn() -> std::io::Result<Stop>) -> Result<(), Error> {
    let port = line.port;
    let mut program = Program::start(line)?;
    program.open_files = open_files::raise();
    let runtime = tokio::runtime::Runtime::new().map_err(Error::Serve)?;
    runtime.block_on(async move {
        let shutdown = shutdown().map_err(Error::Serve)?;
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let listener = TcpListener::bind(address)
            .await
            .map_err(|source| Error::Bind { address, source })?;
        let address = listener.local_addr().map_err(Error::Serve)?;
        tracing::info!(%address, "listening");
        let devices = if let Some(address) = program.listen() {
            Some(bind_for_devices(address).await?)
        } else {
            tracing::info!("not listening for devices: the settings file turns it off");
            None
        };
        tracing::info!(folder = %program.data().working_folder().display(), "keeping the documents");
        tracing::info!(folder = %program.data().path().display(), "keeping what belongs to this device");
        if let Some(web) = &program.web {
            tracing::info!(folder = %web.display(), "serving the web build");
        } else {
            tracing::warn!("{}", crate::web::NO_WEB_BUILD);
        }
        program.serve_with_devices(listener, devices, shutdown).await
    })
}

/// The listener for other devices at `address`, said in the log after the browser's (D3160); with a warning when
/// other machines can reach it.
async fn bind_for_devices(address: SocketAddr) -> Result<TcpListener, Error> {
    let listener = TcpListener::bind(address)
        .await
        .map_err(|source| Error::Bind { address, source })?;
    let address = listener.local_addr().map_err(Error::Serve)?;
    tracing::info!(%address, "listening for devices");
    warn_when_others_reach(address);
    Ok(listener)
}

/// Warns in the log when other machines can reach `address`, as nothing is encrypted and no device proves who it is until
/// E18.9 (D3160, D3212); says whether it warned. The warning stops nothing.
fn warn_when_others_reach(address: SocketAddr) -> bool {
    let reached = !address.ip().is_loopback();
    if reached {
        tracing::warn!(%address, "others on the network can reach this device; what is sent between devices is not encrypted yet");
    }
    reached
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

/// Completes at the first Ctrl-C or Ctrl-Break, whose handlers are in place when this returns. Ctrl-Break is the one
/// stop that one program can send another on Windows, started in a process group of its own, as the device harness
/// of the end-to-end tests does (`tests/e2e/devices`).
#[cfg(windows)]
fn interrupted() -> std::io::Result<Stop> {
    let mut ctrl_c = tokio::signal::windows::ctrl_c()?;
    let mut ctrl_break = tokio::signal::windows::ctrl_break()?;
    Ok(either_stop(
        Box::pin(async move {
            ctrl_c.recv().await;
        }),
        Box::pin(async move {
            ctrl_break.recv().await;
        }),
    ))
}

/// Completes at the first Ctrl-C, as [`interrupted`], or once the standard input closes (`--until-input-closes`).
fn interrupted_or_input_closed() -> std::io::Result<Stop> {
    Ok(either_stop(interrupted()?, input_closed(std::io::stdin())))
}

/// Completes once `input` ends or fails. A thread of its own reads it, as no runtime can cancel a blocking read: the
/// thread is not waited for when the program ends, so an input still open keeps nothing running.
fn input_closed(mut input: impl std::io::Read + Send + 'static) -> Stop {
    let (closed, when_closed) = tokio::sync::oneshot::channel::<()>();
    std::thread::spawn(move || {
        // Whatever comes is passed over: only the end counts.
        let _ = std::io::copy(&mut input, &mut std::io::sink());
        let _ = closed.send(());
    });
    Box::pin(async move {
        // An error means the thread ended without sending, which it does only as the input ended.
        let _ = when_closed.await;
    })
}

/// Completes when `one` or `other` does, whichever comes first.
fn either_stop(one: Stop, other: Stop) -> Stop {
    Box::pin(async move {
        tokio::select! {
            () = one => {}
            () = other => {}
        }
    })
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
            data: Some(data.clone()),
            port: 0,
            author_name: None,
            listen: Some(SocketAddr::from((Ipv4Addr::LOCALHOST, 0))),
            web: None,
            debug: false,
            debug_clock_offset: 0,
            until_input_closes: false,
        };
        let stopped = run_until(line, || Ok(Box::pin(std::future::ready(()))));
        let _ = std::fs::remove_dir_all(&data);
        assert!(stopped.is_ok());
    }

    /// `listen = false` in the settings file: the pages are served, and no other device reaches this one (D3212).
    #[test]
    fn a_program_that_does_not_listen_serves_its_pages_all_the_same() {
        let data = std::env::temp_dir().join(format!("claudia-server-quiet-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("settings.toml"), "format = 1\nlisten = false\n").unwrap();
        let line = || CommandLine {
            data: Some(data.clone()),
            port: 0,
            author_name: None,
            listen: None,
            web: Some(data.clone()),
            debug: false,
            debug_clock_offset: 0,
            until_input_closes: false,
        };
        // Checked before anything listens, so that no test opens a port to the network.
        assert_eq!(Program::start(line()).unwrap().listen(), None);
        let stopped = run_until(line(), || Ok(Box::pin(std::future::ready(()))));
        let _ = std::fs::remove_dir_all(&data);
        assert!(stopped.is_ok(), "{stopped:?}");
    }

    /// The author's name on the command line is the one each document's presence carries, not the settings' name.
    #[test]
    fn the_author_named_on_the_command_line_is_the_documents_author_too() {
        let data = std::env::temp_dir().join(format!("claudia-server-name-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let line = CommandLine {
            data: Some(data.clone()),
            port: 0,
            author_name: Some("Ana".to_owned()),
            listen: Some(SocketAddr::from((Ipv4Addr::LOCALHOST, 0))),
            web: None,
            debug: false,
            debug_clock_offset: 0,
            until_input_closes: false,
        };
        let program = Program::start(line).unwrap();
        let named = (
            program.author_name().to_owned(),
            program.data().settings().author_name().to_owned(),
        );
        drop(program);
        let _ = std::fs::remove_dir_all(&data);
        assert_eq!(named, ("Ana".to_owned(), "Ana".to_owned()));
    }

    /// The handler of Ctrl-C can be put in place, on every system. It stays in this test's process, which nextest
    /// runs alone.
    #[test]
    fn a_ctrl_c_handler_can_be_put_in_place() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async { assert!(interrupted().is_ok()) });
    }

    /// Whether `stop` completes at its first poll.
    fn completes_at_once(mut stop: Stop) -> bool {
        let mut context = std::task::Context::from_waker(std::task::Waker::noop());
        stop.as_mut().poll(&mut context).is_ready()
    }

    /// A stop of two, as on Windows (Ctrl-C and Ctrl-Break), completes at whichever comes first, and not before.
    #[test]
    fn a_stop_of_two_completes_at_either_of_them() {
        let pending = || Box::pin(std::future::pending::<()>()) as Stop;
        let ready = || Box::pin(std::future::ready(())) as Stop;
        assert!(completes_at_once(either_stop(ready(), pending())));
        assert!(completes_at_once(either_stop(pending(), ready())));
        assert!(!completes_at_once(either_stop(pending(), pending())));
    }

    /// An input that stays open until the sender it is made with is dropped, as a pipe from a program that runs on.
    struct OpenInput(std::sync::mpsc::Receiver<()>);

    impl std::io::Read for OpenInput {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            // Ends, as a closed pipe does, once the sender is gone.
            let _ = self.0.recv();
            Ok(0)
        }
    }

    /// The stop of `--until-input-closes` completes once the input ends, and not while it is open.
    #[test]
    fn a_stop_on_the_input_completes_once_it_closes() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let (sender, receiver) = std::sync::mpsc::channel();
        let mut stop = input_closed(OpenInput(receiver));
        let mut context = std::task::Context::from_waker(std::task::Waker::noop());
        assert!(stop.as_mut().poll(&mut context).is_pending());
        drop(sender);
        runtime.block_on(stop);
        runtime.block_on(input_closed(std::io::empty()));
    }

    #[test]
    fn a_warning_is_logged_only_for_an_address_others_can_reach() {
        assert!(!warn_when_others_reach(SocketAddr::from((Ipv4Addr::LOCALHOST, 8766))));
        assert!(warn_when_others_reach(SocketAddr::from((Ipv4Addr::UNSPECIFIED, 8766))));
    }

    #[test]
    fn an_address_for_devices_that_is_taken_is_said() {
        let data = std::env::temp_dir().join(format!("claudia-server-devices-taken-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let line = CommandLine {
            data: Some(data.clone()),
            port: 0,
            author_name: None,
            listen: taken.local_addr().ok(),
            web: None,
            debug: false,
            debug_clock_offset: 0,
            until_input_closes: false,
        };
        let refused = run_until(line, || Ok(Box::pin(std::future::ready(()))));
        let _ = std::fs::remove_dir_all(&data);
        assert!(matches!(refused, Err(Error::Bind { .. })), "{refused:?}");
    }

    #[test]
    fn a_stop_that_cannot_be_set_up_is_said() {
        let data = std::env::temp_dir().join(format!("claudia-server-no-stop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let line = CommandLine {
            data: Some(data.clone()),
            port: 0,
            author_name: None,
            listen: Some(SocketAddr::from((Ipv4Addr::LOCALHOST, 0))),
            web: None,
            debug: false,
            debug_clock_offset: 0,
            until_input_closes: false,
        };
        let refused = run_until(line, || Err(std::io::Error::other("no signals")));
        let _ = std::fs::remove_dir_all(&data);
        assert!(matches!(refused, Err(Error::Serve(_))));
    }
}
