"""The world of the fonts scenarios (E3.13 slices i and k): a server of every app with an administrator and Liberation
Serif in an operator's folder, whose fonts an administrator changes while it runs, and the ways a step reaches a
document's own connection (a style, the history), as a person's window does."""

from __future__ import annotations

import contextlib
import itertools
import json
import tempfile
import urllib.request
from collections.abc import Iterator
from pathlib import Path

from conftest import BUILT, Person, World
from live import hello_params, server
from websockets.sync.client import connect

from claudia_fonts.testing import make_font

ADMIN, ADMIN_PASSWORD = "root", "Root has a password 1"
_versions = itertools.count(1)


class FontsServer:
    """A server of every app with an administrator, and Liberation Serif in an operator's folder."""

    def __init__(self, folder: Path, url: str):
        self.folder = folder
        self.url = url
        self.token: str | None = None

    def call(self, method: str, path: str, body: bytes | None = None, headers: dict | None = None) -> dict:
        request = urllib.request.Request(self.url + path, data=body, headers=headers or {}, method=method)
        with urllib.request.urlopen(request, timeout=60) as answer:
            raw = answer.read()
        return json.loads(raw) if raw else {}

    def admin(self, method: str, path: str, body: dict | bytes, **headers: str) -> dict:
        if self.token is None:
            self.token = self.sign_in()
        data = body if isinstance(body, bytes) else json.dumps(body).encode()
        kind = "application/octet-stream" if isinstance(body, bytes) else "application/json"
        return self.call(method, path, data, {"authorization": f"Bearer {self.token}", "content-type": kind, **headers})

    def sign_in(self) -> str:
        """An administrator's sign-in to Server settings, as the settings page gets it: its token."""
        login = json.dumps({"name": ADMIN, "password": ADMIN_PASSWORD}).encode()
        return self.call("POST", "/api/admin/login", login, {"content-type": "application/json"})["token"]

    def newer_liberation_serif(self) -> None:
        """Server settings ▸ Fonts ▸ Add fonts…: a newer file of Liberation Serif, which replaces the one before."""
        n = next(_versions)
        font = make_font(self.folder / f"LiberationSerif-{n}.ttf", "Liberation Serif", version=f"2.1.{3 + n}")
        held = self.admin("POST", "/api/admin/fonts/files", font.read_bytes(), **{"x-claudia-name": font.name})
        self.admin(
            "POST",
            "/api/admin/fonts/collections",
            {"name": f"liberation-{n:04}", "licence": "OFL-1.1", "may_go": "anywhere", "files": [held["token"]]},
        )


def put_administrators(state: Path) -> None:
    """The administrator, saved in ``state`` as a server saves it (cheap hashing: a test fixture)."""
    from claudia_server.admin import AdminDirectory
    from claudia_server.server_settings import save_admins

    admins = AdminDirectory(cost=2**10)
    admins.add(ADMIN, ADMIN_PASSWORD, added="2026-11-30T00:00:00Z")
    save_admins(state, admins)


@contextlib.contextmanager
def fonts_server_running() -> Iterator[FontsServer]:
    """The server, for as long as the ``with`` lasts."""
    with tempfile.TemporaryDirectory(prefix="claudia-fonts-") as folder:
        root = Path(folder)
        shelf = root / "operator" / "liberation"
        shelf.mkdir(parents=True)
        (shelf / "collection.json").write_text(
            json.dumps({"format": 1, "name": "liberation", "licence": "OFL-1.1", "redistributable": True})
        )
        make_font(shelf / "LiberationSerif-Regular.ttf", "Liberation Serif", version="2.1.3")
        put_administrators(root / "state")
        with server(root, "--fonts", str(root / "operator"), "--web", str(BUILT)) as running:
            yield FontsServer(root, running.url)


def add_style(person: Person, name: str, *, font: str | None = None) -> None:
    """A style made by ``person`` through the document's own connection, the way the Style menu makes one: deviated from
    Body text, then named. Without a ``font`` of its own it differs by its slant, and inherits the font."""
    css = {"font-family": font} if font else {"font-style": "italic"}
    if person.app == "composes":
        request = ("deviate_style", {"parent": "body", "paragraphs": [], "set": css})
    else:
        request = ("deviate_object_style", {"parent": "body-text", "objects": [], "set": css})
    made = connected(person, request)[-1]
    connected(person, ("rename_style", {"style": made["style"], "name": name}))


def history(person: Person) -> list[dict]:
    """The document's history, as its history panel gets it."""
    return connected(person, ("log", {}))[-1]


def connected(person: Person, *requests: tuple[str, dict]) -> list:
    """The answers to ``requests``, sent through the document's own connection as ``person``."""
    url = f"{person.url.replace('http', 'ws', 1)}/api/{person.app}/docs/{person.document}/ws"
    results = []
    with connect(url, open_timeout=30) as ws:
        hello = ("hello", hello_params(person.name.lower(), person.password))
        for n, (method, params) in enumerate([hello, *requests], start=1):
            ws.send(json.dumps({"id": n, "method": method, "params": params}))
            while (answer := json.loads(ws.recv(timeout=60))).get("id") != n:
                pass
            assert answer.get("ok"), f"{method} was refused: {answer}"
            results.append(answer["result"])
    return results[1:]


def joining(world: World, owner: Person, name: str, role: str) -> Person:
    person = Person(world.browser, world.url, owner.document, name, owner.app)
    world.people[name] = person
    owner.share(person, role)
    person.open()
    person.wait_until_open()
    return person
