//! The core on a thread of its own, beside GTK's main loop.

use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::thread::JoinHandle;

use claudia_server::program::{CommandLine, Program};
use tokio::net::TcpListener;
use tokio::sync::oneshot;

/// The running core. `stop` ends it and waits until every document is closed.
pub struct Core {
    stop: oneshot::Sender<()>,
    thread: JoinHandle<()>,
}

/// Where the core serves, or why it could not start.
pub type Started = oneshot::Receiver<Result<SocketAddr, String>>;

impl Core {
    pub fn start(data: PathBuf, web: PathBuf, port: u16) -> (Self, Started) {
        let (stop, stopped) = oneshot::channel();
        let (say, started) = oneshot::channel();
        let thread = std::thread::spawn(move || {
            if let Err(why) = run(data, web, port, say, stopped) {
                eprintln!("trial: the core ended: {why}");
            }
        });
        (Self { stop, thread }, started)
    }

    pub fn stop(self) {
        let _ = self.stop.send(());
        let _ = self.thread.join();
    }
}

fn run(
    data: PathBuf,
    web: PathBuf,
    port: u16,
    say: oneshot::Sender<Result<SocketAddr, String>>,
    stopped: oneshot::Receiver<()>,
) -> Result<(), String> {
    let line = CommandLine {
        data: Some(data),
        port,
        listen: None,
        web: Some(web),
        debug: false,
        debug_clock_offset: 0,
        until_input_closes: false,
    };
    let begun = Program::start(line)
        .map_err(|error| error.to_string())
        .and_then(|program| {
            let runtime = tokio::runtime::Runtime::new().map_err(|error| error.to_string())?;
            let listener = runtime
                .block_on(TcpListener::bind((Ipv4Addr::LOCALHOST, port)))
                .map_err(|error| format!("port {port} on this computer: {error}"))?;
            let address = listener.local_addr().map_err(|error| error.to_string())?;
            Ok((program, runtime, listener, address))
        });
    let (program, runtime, listener, address) = match begun {
        Ok(begun) => begun,
        Err(why) => {
            let _ = say.send(Err(why.clone()));
            return Err(why);
        }
    };
    let _ = say.send(Ok(address));
    // No other devices in the trial.
    let served = runtime.block_on(program.serve(listener, async {
        let _ = stopped.await;
    }));
    served.map_err(|error| error.to_string())
}
