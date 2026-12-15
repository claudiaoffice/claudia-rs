"""Windows of a document: one that made it, the answer to a single hello, and what a window was told meanwhile."""

from __future__ import annotations

from typing import Any

from peer import Peer, Server
from people import ANN, ANN_PW


def made(server: Server, doc: str, *, user: str = ANN, password: str = ANN_PW, **hello: Any) -> Peer:
    """A window of ``user`` in the new document ``doc``, which it made: the hello must be welcomed."""
    peer = Peer(server, doc=doc, user=user, password=password, create=True, **hello)
    if not peer.hello["ok"]:
        peer.close()
        raise AssertionError(f"the document was not made: {peer.hello}")
    return peer


def answer(server: Server, doc: str, *, user: str = ANN, password: str = ANN_PW, **hello: Any) -> dict[str, Any]:
    """The answer to a hello at ``doc``; the window closes again."""
    with Peer(server, doc=doc, user=user, password=password, **hello) as peer:
        return peer.hello


def heard(peer: Peer, kind: str) -> list[dict[str, Any]]:
    """The ephemeral events of ``kind`` pushed to ``peer`` so far, made sure of by a ``ping``."""
    peer.request("ping")  # frames pushed meanwhile arrive in front of the answer
    ephemeral = [frame["data"] for frame in peer.pushed if frame.get("event") == "ephemeral"]
    return [data for data in ephemeral if data.get("kind") == kind]
