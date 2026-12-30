//! The web server: the web build at `/`, and the documents' `WebSocket` route.

mod common;

use std::path::Path;

use clap::Parser;
use claudia_server::program::{CommandLine, Program};
use common::Scratch;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;

/// A program on a free port of 127.0.0.1, serving the web build in `web` if given, until `stop` is sent or dropped.
#[expect(
    clippy::unwrap_used,
    reason = "a helper of the tests, where a panic is the failure wanted"
)]
async fn serve(scratch: &Scratch, web: Option<&Path>) -> (String, oneshot::Sender<()>) {
    let data = scratch.path().join("data");
    let mut arguments = vec!["claudia".into(), "--data".into(), data.into_os_string()];
    if let Some(web) = web {
        arguments.extend(["--web".into(), web.as_os_str().to_owned()]);
    }
    let program = Program::start(CommandLine::parse_from(arguments)).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let (stop, stopped) = oneshot::channel::<()>();
    tokio::spawn(program.serve(listener, async {
        let _ = stopped.await;
    }));
    (address, stop)
}

/// The status line and body of a GET of `path`.
async fn get(address: &str, path: &str) -> (String, String) {
    request(address, path, "Connection: close\r\n").await
}

/// The status line and body of a GET of `path` with the header lines `headers`.
#[expect(
    clippy::unwrap_used,
    reason = "a helper of the tests, where a panic is the failure wanted"
)]
async fn request(address: &str, path: &str, headers: &str) -> (String, String) {
    let mut stream = TcpStream::connect(address).await.unwrap();
    let request = format!("GET {path} HTTP/1.1\r\nHost: {address}\r\n{headers}\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();
    let status = response.lines().next().unwrap().to_owned();
    let body = response.split_once("\r\n\r\n").unwrap().1.to_owned();
    (status, body)
}

#[tokio::test]
async fn the_web_build_is_served_at_the_root() {
    let scratch = Scratch::new("web-build");
    let web = scratch.path().join("web");
    std::fs::create_dir_all(web.join("_nuxt")).unwrap();
    std::fs::write(web.join("index.html"), "<p>claudia</p>").unwrap();
    std::fs::write(web.join("_nuxt").join("app.js"), "let a = 1;").unwrap();
    let (address, _stop) = serve(&scratch, Some(&web)).await;
    assert_eq!(
        get(&address, "/").await,
        ("HTTP/1.1 200 OK".into(), "<p>claudia</p>".into())
    );
    assert_eq!(get(&address, "/_nuxt/app.js").await.1, "let a = 1;");
    assert_eq!(get(&address, "/missing.js").await.0, "HTTP/1.1 404 Not Found");
    assert_eq!(get(&address, "/_nuxt/x.css").await.0, "HTTP/1.1 404 Not Found");
}

#[tokio::test]
async fn without_a_web_build_the_root_says_how_to_make_one() {
    let scratch = Scratch::new("web-none");
    let (address, _stop) = serve(&scratch, None).await;
    let (status, body) = get(&address, "/").await;
    assert_eq!(status, "HTTP/1.1 404 Not Found");
    assert!(body.contains("npm run build"), "{body}");
    assert_eq!(get(&address, "/admin").await.1, "");
}

#[tokio::test]
async fn a_documents_websocket_route_asked_for_without_an_upgrade_is_refused_not_answered_with_the_page() {
    let scratch = Scratch::new("web-socket");
    let web = scratch.path().join("web");
    std::fs::create_dir_all(&web).unwrap();
    std::fs::write(web.join("index.html"), "<p>claudia</p>").unwrap();
    let (address, _stop) = serve(&scratch, Some(&web)).await;
    let (status, body) = request(&address, "/api/docs/abc/ws", "Connection: close\r\n").await;
    assert!(status.starts_with("HTTP/1.1 4"), "{status}");
    assert!(!body.contains("claudia"), "{body}");
}

#[tokio::test]
async fn a_path_of_the_web_client_is_answered_with_its_page() {
    let scratch = Scratch::new("web-client-path");
    let web = scratch.path().join("web");
    std::fs::create_dir_all(&web).unwrap();
    std::fs::write(web.join("index.html"), "<p>claudia</p>").unwrap();
    let (address, _stop) = serve(&scratch, Some(&web)).await;
    assert_eq!(
        get(&address, "/admin").await,
        ("HTTP/1.1 200 OK".into(), "<p>claudia</p>".into())
    );
    assert_eq!(get(&address, "/docs/x").await.1, "<p>claudia</p>");
}

/// After an update, the first start shows the newer pages: neither a browser nor a desktop client keeps the old ones.
#[tokio::test]
async fn nothing_of_the_web_build_is_kept_by_who_asked_for_it() {
    let scratch = Scratch::new("web-not-kept");
    let web = scratch.path().join("web");
    std::fs::create_dir_all(&web).unwrap();
    std::fs::write(web.join("index.html"), "<p>claudia</p>").unwrap();
    std::fs::write(web.join("app.js"), "let a = 1;").unwrap();
    let (address, _stop) = serve(&scratch, Some(&web)).await;
    for path in ["/", "/app.js", "/docs/x"] {
        let mut stream = TcpStream::connect(&address).await.unwrap();
        let request = format!("GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n");
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).await.unwrap();
        assert!(response.starts_with("HTTP/1.1 200"), "{path}: {response}");
        assert!(response.contains("cache-control: no-store\r\n"), "{path}: {response}");
    }
}
