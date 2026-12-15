"""A stub of a protocol 4 server: enough of the handshake, ``ping`` and ``joined`` to show that the harness speaks
to a server it knows only by its URL. It runs in a thread of the test process, on a free port of this computer.

It answers what protocol 4 says (``doc/protocol/protocol-4.md``, 3b to 3d), with made-up ids, and keeps nothing.
"""

from __future__ import annotations

import itertools
import json
import re
import threading
from http import HTTPStatus
from types import TracebackType
from typing import Any

from websockets.datastructures import Headers
from websockets.exceptions import ConnectionClosed
from websockets.http11 import Request, Response
from websockets.sync.server import Server, ServerConnection, serve

STUB_PASSWORD = "Correct-Horse-9"
PROTOCOL = 4
SOCKET_PATH = re.compile(r"/api/(?P<app>composes|computes|creates)/docs/(?P<doc>[^/]+)/ws")
COLORS = ["#d6477a", "#2f7ec4", "#3d9a4f"]
CLOSE_UNAUTHORIZED = 4401
CLOSE_NOT_FOUND = 4404
CLOSE_BAD_HELLO = 4400


class Stub:
    """``with Stub() as stub:`` serves at ``stub.url`` until the block ends."""

    def __init__(self) -> None:
        self.forwarded_for: dict[str, list[str | None]] = {"socket": [], "http": []}
        self.hellos: list[dict[str, Any]] = []
        self._server: Server = serve(self._session, "127.0.0.1", 0, process_request=self._health)
        self._thread = threading.Thread(target=self._server.serve_forever, daemon=True)
        self._lock = threading.Lock()
        self._documents: dict[tuple[str, str], list[tuple[ServerConnection, dict[str, Any]]]] = {}
        self._ids = itertools.count(1)
        port = self._server.socket.getsockname()[1]
        self.url = f"http://127.0.0.1:{port}"

    def __enter__(self) -> Stub:
        self._thread.start()
        return self

    def __exit__(
        self, kind: type[BaseException] | None, error: BaseException | None, trace: TracebackType | None
    ) -> None:
        self._server.shutdown()
        self._thread.join()

    def _health(self, connection: ServerConnection, request: Request) -> Response | None:
        if request.path != "/api/health":
            self.forwarded_for["socket"].append(request.headers.get("X-Forwarded-For"))
            return None
        self.forwarded_for["http"].append(request.headers.get("X-Forwarded-For"))
        return Response(HTTPStatus.OK, "OK", Headers({"Content-Type": "text/plain", "Content-Length": "3"}), b"ok\n")

    def _session(self, connection: ServerConnection) -> None:
        request = connection.request
        place = SOCKET_PATH.fullmatch(request.path) if request else None
        if place is None:
            connection.close(CLOSE_NOT_FOUND, "no such document")
            return
        key = (place["app"], place["doc"])
        hello = json.loads(connection.recv())
        person = self._admit(connection, key, hello)
        if person is None:
            return
        try:
            for message in connection:
                _answer(connection, json.loads(message))
        finally:
            self._leave(connection, key, person)

    def _admit(
        self, connection: ServerConnection, key: tuple[str, str], hello: dict[str, Any]
    ) -> dict[str, Any] | None:
        params = hello.get("params") or {}
        self.hellos.append(params)
        if hello.get("method") != "hello" or params.get("protocol") != PROTOCOL:
            _refuse(connection, hello, "protocol", CLOSE_BAD_HELLO)
            return None
        with self._lock:
            known = key in self._documents
            if params.get("password") != STUB_PASSWORD or not (known or params.get("create")):
                _refuse(connection, hello, "unauthorized", CLOSE_UNAUTHORIZED)
                return None
            number = next(self._ids)
            person = {"id": number, "user": params["user"], "color": COLORS[number % len(COLORS)]}
            others = self._documents.setdefault(key, [])
            _tell(others, {"event": "joined", "data": person})
            people = [p for _, p in others] + [person]
            others.append((connection, person))
        connection.send(json.dumps({"id": hello["id"], "ok": True, "result": _welcome(key, params, person, people)}))
        return person

    def _leave(self, connection: ServerConnection, key: tuple[str, str], person: dict[str, Any]) -> None:
        with self._lock:
            others = self._documents[key]
            others.remove((connection, person))
            _tell(others, {"event": "left", "data": {"id": person["id"], "user": person["user"]}})


def _welcome(
    key: tuple[str, str], params: dict[str, Any], person: dict[str, Any], people: list[dict[str, Any]]
) -> dict[str, Any]:
    app, doc = key
    return {
        "protocol": PROTOCOL,
        "supported": [PROTOCOL],
        "user": person["user"],
        "role": "owner" if params.get("create") else "editor",
        "doc": doc,
        "app": app,
        "branch": "main",
        "version": "v0",
        "id": person["id"],
        "color": person["color"],
        "locale": params.get("locale") or "en",
        "people": people,
        "presence": [],
        "checkpoints": [],
        "limits": {"max_text": 32767},
        "created": bool(params.get("create")),
    }


def _tell(others: list[tuple[ServerConnection, dict[str, Any]]], event: dict[str, Any]) -> None:
    """Sends ``event`` to every window of a document that is still open; one that closed is told nothing."""
    for other, _ in others:
        try:
            other.send(json.dumps(event))
        except ConnectionClosed:
            pass


def _answer(connection: ServerConnection, frame: dict[str, Any]) -> None:
    if frame.get("method") == "ping":
        reply: dict[str, Any] = {"ok": True, "result": {"version": "v0", "branch": "main"}}
    else:
        reply = {"ok": False, "error": {"code": "unknown_method", "message": "the stub knows only ping"}}
    connection.send(json.dumps({"id": frame.get("id"), **reply}))


def _refuse(connection: ServerConnection, hello: dict[str, Any], code: str, close_code: int) -> None:
    connection.send(json.dumps({"id": hello.get("id"), "ok": False, "error": {"code": code, "message": code}}))
    connection.close(close_code, code)
