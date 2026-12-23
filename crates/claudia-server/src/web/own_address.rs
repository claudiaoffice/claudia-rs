//! The check on every request (Taiga #1195, D3101). The program listens on 127.0.0.1 only, but a web page in a browser
//! on the same computer could still reach it: through DNS rebinding, a name of its own that points at 127.0.0.1, which
//! the `Host` header gives away; and by opening a window's `WebSocket` from its own site, which the `Origin` header
//! gives away. So a request whose `Host` is not the program's own listener is refused, and so is one whose `Origin` is
//! not the program's own page: a `WebSocket`, or a script that asks for the list of documents (D3099).

use axum::Router;
use axum::extract::{Request, State};
use axum::http::header::{HOST, ORIGIN};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};

/// `router`, which answers only a request that comes to the program's own listener at `port`; it refuses every other
/// with 403, before any of its routes or its fallback sees it.
pub(super) fn only_for_own_address(router: Router, port: u16) -> Router {
    router.layer(middleware::from_fn_with_state(OwnAddress::new(port), check))
}

/// The names the program's own listener is reached by: 127.0.0.1 or localhost, at its port.
#[derive(Debug, Clone, Copy)]
struct OwnAddress {
    /// The port of the listener the windows are served on.
    port: u16,
}

/// Why a request was refused: said in the log, which never holds the request's path, as it names a document (coding
/// standards §6), nor what the headers said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Refusal {
    /// The `Host` header is missing, or names another computer or another port.
    ForeignHost,
    /// The `Origin` header names another page than the program's own.
    ForeignOrigin,
}

impl OwnAddress {
    /// The program's own address, on the listener at `port`.
    const fn new(port: u16) -> Self {
        Self { port }
    }

    /// Why a request with the headers `headers` is refused, if it is.
    fn refusal(self, headers: &HeaderMap) -> Option<Refusal> {
        let host = headers.get(HOST).and_then(|host| host.to_str().ok());
        if !host.is_some_and(|host| self.is_host(host)) {
            return Some(Refusal::ForeignHost);
        }
        // A browser names the page a WebSocket or a script's request to another site comes from. It names none for a
        // link followed, for the page's own reads, or for a picture or a script another page embeds, which that page
        // cannot read, as no answer here allows it (no CORS header is sent) and none is a script but the web build's.
        let origin = headers.get(ORIGIN).map(|origin| origin.to_str().unwrap_or_default());
        let foreign_origin = origin.is_some_and(|origin| !self.is_origin(origin));
        foreign_origin.then_some(Refusal::ForeignOrigin)
    }

    /// Whether `host`, a `Host` header, names the program's own listener. A name is the same in any case; one without
    /// a port is at HTTP's own, 80, which a browser leaves out.
    fn is_host(self, host: &str) -> bool {
        let (name, port) = host.rsplit_once(':').unwrap_or((host, "80"));
        let own_name = name == "127.0.0.1" || name.eq_ignore_ascii_case("localhost");
        own_name && port == self.port.to_string()
    }

    /// Whether `origin`, an `Origin` header, names the program's own page, which is served over plain HTTP.
    fn is_origin(self, origin: &str) -> bool {
        origin.strip_prefix("http://").is_some_and(|host| self.is_host(host))
    }
}

/// Passes `request` on to `next` when it comes for the program at `own`; refuses it, 403, and logs why, when not.
async fn check(State(own): State<OwnAddress>, request: Request, next: Next) -> Response {
    match own.refusal(request.headers()) {
        None => next.run(request).await,
        Some(refusal) => {
            tracing::warn!(
                ?refusal,
                "refused a request that was not for this program's own address"
            );
            StatusCode::FORBIDDEN.into_response()
        }
    }
}

#[cfg(test)]
mod tests;
