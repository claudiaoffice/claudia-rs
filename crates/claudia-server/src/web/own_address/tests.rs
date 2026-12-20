use axum::http::HeaderValue;

use super::*;

const OWN: OwnAddress = OwnAddress::new(8766);

/// The headers `pairs`, each a name and its value.
fn headers(pairs: &[(&str, &[u8])]) -> HeaderMap {
    let mut headers = HeaderMap::new();
    for (name, value) in pairs {
        let name: axum::http::HeaderName = name.parse().unwrap();
        headers.append(name, HeaderValue::from_bytes(value).unwrap());
    }
    headers
}

#[test]
fn a_request_for_the_own_listener_is_passed_on() {
    assert_eq!(OWN.refusal(&headers(&[("host", b"127.0.0.1:8766")])), None);
    assert_eq!(OWN.refusal(&headers(&[("host", b"localhost:8766")])), None);
    assert_eq!(OWN.refusal(&headers(&[("host", b"LOCALHOST:8766")])), None);
}

#[test]
fn a_request_for_another_name_or_port_or_none_is_refused() {
    for host in [
        &b"rebound.example:8766"[..],
        b"127.0.0.1:8767",
        b"127.0.0.1:08766",
        b"127.0.0.1",
        b"localhost",
        b"127.0.0.1:8766.rebound.example",
        b"127.0.0.10:8766",
        b"[::1]:8766",
        b"",
        b"localhost:8766\xff",
    ] {
        assert_eq!(
            OWN.refusal(&headers(&[("host", host)])),
            Some(Refusal::ForeignHost),
            "{host:?}"
        );
    }
    assert_eq!(OWN.refusal(&HeaderMap::new()), Some(Refusal::ForeignHost));
}

/// A foreign `Host` is said before a foreign `Origin`: either refuses, and the `Host` is what DNS rebinding gives away.
#[test]
fn a_foreign_host_is_said_before_a_foreign_origin() {
    let request = headers(&[
        ("host", b"rebound.example:8766"),
        ("upgrade", b"websocket"),
        ("origin", b"http://rebound.example:8766"),
    ]);
    assert_eq!(OWN.refusal(&request), Some(Refusal::ForeignHost));
}

/// The headers of a `WebSocket` to the own listener from the page at `origin`, if given.
fn websocket_from(origin: Option<&[u8]>) -> HeaderMap {
    let mut request = headers(&[("host", b"127.0.0.1:8766"), ("upgrade", b"WebSocket")]);
    if let Some(origin) = origin {
        request.insert(ORIGIN, HeaderValue::from_bytes(origin).unwrap());
    }
    request
}

#[test]
fn a_websocket_from_the_own_page_or_from_no_page_is_passed_on() {
    assert_eq!(OWN.refusal(&websocket_from(Some(b"http://127.0.0.1:8766"))), None);
    assert_eq!(OWN.refusal(&websocket_from(Some(b"http://localhost:8766"))), None);
    assert_eq!(OWN.refusal(&websocket_from(None)), None);
}

#[test]
fn a_websocket_from_another_page_is_refused() {
    for origin in [
        &b"http://elsewhere.example"[..],
        b"http://127.0.0.1:8767",
        b"https://127.0.0.1:8766",
        b"127.0.0.1:8766",
        b"null",
        b"",
        b"http://localhost:8766\xff",
    ] {
        let refused = OWN.refusal(&websocket_from(Some(origin)));
        assert_eq!(refused, Some(Refusal::ForeignOrigin), "{origin:?}");
    }
}

/// Only a `WebSocket`'s `Origin` is checked (D3101): a plain request from another page reads nothing it may not, as
/// the browser keeps the answer from that page.
#[test]
fn a_plain_request_is_not_refused_for_its_origin() {
    let request = headers(&[("host", b"127.0.0.1:8766"), ("origin", b"http://elsewhere.example")]);
    assert_eq!(OWN.refusal(&request), None);
}

#[test]
fn an_upgrade_to_something_else_is_no_websocket() {
    let request = headers(&[
        ("host", b"127.0.0.1:8766"),
        ("upgrade", b"h2c"),
        ("origin", b"http://elsewhere.example"),
    ]);
    assert_eq!(OWN.refusal(&request), None);
}

/// A browser leaves HTTP's own port out of `Host` and `Origin`: a program on port 80 is reached so.
#[test]
fn on_port_80_a_host_and_an_origin_without_a_port_are_the_own() {
    let own = OwnAddress::new(80);
    assert_eq!(own.refusal(&headers(&[("host", b"localhost")])), None);
    assert_eq!(own.refusal(&headers(&[("host", b"127.0.0.1:80")])), None);
    let socket = headers(&[
        ("host", b"127.0.0.1"),
        ("upgrade", b"websocket"),
        ("origin", b"http://localhost"),
    ]);
    assert_eq!(own.refusal(&socket), None);
    assert_eq!(
        own.refusal(&headers(&[("host", b"127.0.0.1:")])),
        Some(Refusal::ForeignHost)
    );
}
