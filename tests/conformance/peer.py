"""A client of a running server, spoken to over its WebSocket as a window does: the ``Peer`` of the source's server
tests (``test_server_app.py`` at 52af93e), on a real socket to a URL instead of Starlette's in-process test client."""

from __future__ import annotations

import json
from contextlib import ExitStack
from dataclasses import dataclass
from typing import Any

from websockets.exceptions import ConnectionClosed
from websockets.sync.client import connect

WAIT_SECONDS = 30.0
NO_CLOSE_FRAME = 1006


@dataclass(frozen=True)
class Server:
    """A server under test: where it answers (``http://host:port``), the protocol version its clients speak, and the
    address its clients say they come from (``X-Forwarded-For``), so that the server counts each test as a client of
    its own (D3017)."""

    url: str
    protocol: int = 3
    address: str | None = None

    def headers(self) -> dict[str, str]:
        """What every socket and HTTP request of this client carries."""
        return {} if self.address is None else {"X-Forwarded-For": self.address}

    def socket_url(self, app: str, doc: str) -> str:
        """The WebSocket of the document ``doc`` of ``app``; a server of every app tells them apart by the path."""
        return f"ws{self.url.removeprefix('http')}/api/{app}/docs/{doc}/ws"


class Peer:
    """One WebSocket connection to a document that has said hello. Events that arrive while it waits for an answer
    are kept, in order, in ``pushed``. ``more`` goes into the hello as it is (``upload``, ``recovery_key``, …). Used as
    a block (``with Peer(...) as peer:``) it closes at the block's end."""

    def __init__(
        self,
        server: Server,
        *,
        doc: str,
        user: str,
        password: str,
        app: str = "composes",
        create: bool = False,
        locale: str | None = None,
        headers: dict[str, str] | None = None,
        **more: Any,
    ) -> None:
        self._open = ExitStack()
        self.socket = self._open.enter_context(
            connect(
                server.socket_url(app, doc),
                additional_headers={**server.headers(), **(headers or {})},
                open_timeout=WAIT_SECONDS,
            )
        )
        self.pushed: list[dict[str, Any]] = []
        self._next = 0
        params: dict[str, Any] = {"protocol": server.protocol, "user": user, "password": password, "create": create}
        if locale is not None:
            params["locale"] = locale
        params.update(more)
        try:
            self.hello = self.request("hello", params)
        except BaseException:
            self.close()
            raise

    def request(self, method: str, params: dict[str, Any] | None = None) -> dict[str, Any]:
        """The whole answer frame to one request: ``{"ok": true, "result": …}`` or ``{"ok": false, "error": …}``."""
        self._next += 1
        self.socket.send(json.dumps({"id": self._next, "method": method, "params": params}))
        return self.wait_for(self._next)

    def ok(self, method: str, params: dict[str, Any] | None = None) -> Any:
        """The result of a request that must succeed."""
        answer = self.request(method, params)
        if not answer.get("ok"):
            raise AssertionError(f"{method} {params} was refused: {answer}")
        return answer["result"]

    def wait_for(self, request_id: int) -> dict[str, Any]:
        """The answer to the request ``request_id``, keeping the frames before it in ``pushed``."""
        while True:
            frame = self.receive()
            if frame.get("id") == request_id:
                return frame
            self.pushed.append(frame)

    def receive(self) -> dict[str, Any]:
        """The next frame, whatever it is."""
        frame: dict[str, Any] = json.loads(self.socket.recv(timeout=WAIT_SECONDS))
        return frame

    def close(self) -> None:
        self._open.close()

    def __enter__(self) -> Peer:
        return self

    def __exit__(self, *_: object) -> None:
        self.close()


def refused(server: Server, **hello: Any) -> tuple[int, str | None]:
    """The close code and the error code when the handshake fails (``None`` for the error if there was no answer)."""
    try:
        peer = Peer(server, **hello)
    except ConnectionClosed as closed:
        return _close_code(closed), None
    try:
        if peer.hello["ok"]:
            raise AssertionError(f"the server welcomed a hello it should refuse: {peer.hello}")
        error = peer.hello["error"]["code"]
        peer.receive()
    except ConnectionClosed as closed:
        return _close_code(closed), error
    finally:
        peer.close()
    raise AssertionError(f"the server kept the socket open after refusing: {peer.hello}")


def _close_code(closed: ConnectionClosed) -> int:
    return closed.rcvd.code if closed.rcvd is not None else NO_CLOSE_FRAME
