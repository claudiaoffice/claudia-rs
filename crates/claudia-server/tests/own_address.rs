//! The check on every request (Taiga #1195, D3101): a request whose `Host` is not the program's own listener, and a
//! `WebSocket` whose `Origin` is not the program's own, are refused, so that a web page in a browser on the same
//! computer reaches the program neither through DNS rebinding nor across sites.

mod common;

use clap::Parser;
use claudia_server::program::{CommandLine, Program};
use common::Scratch;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;

/// A program on a free port of 127.0.0.1, serving a web build that reads "claudia" and the debug route, until the
/// sender is dropped; and its port.
#[expect(
    clippy::unwrap_used,
    reason = "a helper of the tests, where a panic is the failure wanted"
)]
async fn serve(scratch: &Scratch) -> (u16, oneshot::Sender<()>) {
    let web = scratch.path().join("web");
    std::fs::create_dir_all(&web).unwrap();
    std::fs::write(web.join("index.html"), "<p>claudia</p>").unwrap();
    let data = scratch.path().join("data");
    let arguments = [
        "claudia".into(),
        "--data".into(),
        data.into_os_string(),
        "--web".into(),
        web.into_os_string(),
        "--debug".into(),
    ];
    let program = Program::start(CommandLine::parse_from(arguments)).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (stop, stopped) = oneshot::channel::<()>();
    tokio::spawn(program.serve(listener, async {
        let _ = stopped.await;
    }));
    (port, stop)
}

/// The status line of a GET of `path` from the program on `port`, with the header lines `headers` and no others.
#[expect(
    clippy::unwrap_used,
    reason = "a helper of the tests, where a panic is the failure wanted"
)]
async fn status(port: u16, path: &str, headers: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let request = format!("GET {path} HTTP/1.1\r\n{headers}Connection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();
    response.lines().next().unwrap().to_owned()
}

/// The status line of a GET of the web client's page with the `Host` header `host`.
async fn page_with_host(port: u16, host: &str) -> String {
    status(port, "/", &format!("Host: {host}\r\n")).await
}

/// Whether a `WebSocket` to a document's route on `port` opens, with the `Origin` header `origin` if given.
#[expect(
    clippy::unwrap_used,
    reason = "a helper of the tests, where a panic is the failure wanted"
)]
async fn socket_opens(port: u16, origin: Option<&str>) -> bool {
    let mut request = format!("ws://127.0.0.1:{port}/api/docs/00000000000000000000000000000009-1/ws")
        .into_client_request()
        .unwrap();
    if let Some(origin) = origin {
        request
            .headers_mut()
            .insert("origin", HeaderValue::from_str(origin).unwrap());
    }
    tokio_tungstenite::connect_async(request).await.is_ok()
}

/// Must not break: E18.2. The key risk of the check on every request (Taiga #1195): a web page on the same computer
/// reads documents through DNS rebinding, its own name for 127.0.0.1 in the `Host` header, or opens a window's
/// `WebSocket` from its own site.
#[tokio::test]
async fn must_not_break_a_foreign_host_and_a_foreign_origin_are_refused() {
    let scratch = Scratch::new("own-address-foreign");
    let (port, _stop) = serve(&scratch).await;
    let forbidden = "HTTP/1.1 403 Forbidden";
    assert_eq!(
        page_with_host(port, &format!("rebound.example:{port}")).await,
        forbidden
    );
    let fingerprint = "/debug/documents/00000000000000000000000000000009-1/fingerprint";
    let rebound = format!("Host: rebound.example:{port}\r\n");
    assert_eq!(status(port, fingerprint, &rebound).await, forbidden);
    assert!(!socket_opens(port, Some("http://elsewhere.example")).await);
}

#[tokio::test]
async fn the_programs_own_host_is_served_by_address_and_by_name() {
    let scratch = Scratch::new("own-address-own-host");
    let (port, _stop) = serve(&scratch).await;
    let ok = "HTTP/1.1 200 OK";
    assert_eq!(page_with_host(port, &format!("127.0.0.1:{port}")).await, ok);
    assert_eq!(page_with_host(port, &format!("localhost:{port}")).await, ok);
    assert_eq!(page_with_host(port, &format!("LocalHost:{port}")).await, ok);
}

#[tokio::test]
async fn a_host_on_another_port_or_with_none_or_none_at_all_is_refused() {
    let scratch = Scratch::new("own-address-other-port");
    let (port, _stop) = serve(&scratch).await;
    let forbidden = "HTTP/1.1 403 Forbidden";
    let other = port.wrapping_add(1);
    assert_eq!(page_with_host(port, &format!("127.0.0.1:{other}")).await, forbidden);
    assert_eq!(page_with_host(port, &format!("localhost:{other}")).await, forbidden);
    assert_eq!(page_with_host(port, "127.0.0.1").await, forbidden);
    assert_eq!(page_with_host(port, "localhost").await, forbidden);
    assert_eq!(page_with_host(port, &format!("127.0.0.2:{port}")).await, forbidden);
    assert_eq!(
        page_with_host(port, &format!("127.0.0.1:{port}.rebound.example")).await,
        forbidden
    );
    assert_eq!(status(port, "/", "").await, forbidden);
}

#[tokio::test]
async fn a_websocket_from_the_programs_own_page_opens() {
    let scratch = Scratch::new("own-address-own-origin");
    let (port, _stop) = serve(&scratch).await;
    assert!(socket_opens(port, Some(&format!("http://127.0.0.1:{port}"))).await);
    assert!(socket_opens(port, Some(&format!("http://localhost:{port}"))).await);
}

/// A browser always says where a `WebSocket` comes from; a client that says nothing is no web page, as these tests'
/// own clients are not.
#[tokio::test]
async fn a_websocket_that_names_no_origin_opens() {
    let scratch = Scratch::new("own-address-no-origin");
    let (port, _stop) = serve(&scratch).await;
    assert!(socket_opens(port, None).await);
}

#[tokio::test]
async fn a_websocket_from_another_port_another_scheme_or_an_opaque_origin_is_refused() {
    let scratch = Scratch::new("own-address-other-origin");
    let (port, _stop) = serve(&scratch).await;
    let other = port.wrapping_add(1);
    assert!(!socket_opens(port, Some(&format!("http://127.0.0.1:{other}"))).await);
    assert!(!socket_opens(port, Some(&format!("https://127.0.0.1:{port}"))).await);
    assert!(!socket_opens(port, Some("null")).await);
}
