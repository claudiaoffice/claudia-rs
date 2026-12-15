"""The people of the suite's documents: their names and passwords, letting them in, and the document of all three."""

from __future__ import annotations

from peer import Peer, Server

ANN, ANN_PW = "Annabelle", "Correct-Horse-9"
"""The owner: the one who makes the document."""
BEN, BEN_PW = "Bertram", "Battery-Staple-7"
"""The second person: an editor, unless a test says otherwise."""
VERA, VERA_PW = "Cornelia", "Purple-Monkey-5"
"""The third person: a viewer, unless a test says otherwise."""
NEW_PW = "Fresh-Start-42"
"""A password a person changes to."""


def add(owner: Peer, name: str, password: str, role: str) -> None:
    """The owner lets ``name`` in as ``role``, as a person does: over the protocol."""
    owner.ok("add_user", {"name": name, "password": password, "role": role})


class World:
    """A text document of Ann's with Bertram in it as an editor and Cornelia as a viewer, and the windows opened on
    it; ``close`` closes them all."""

    def __init__(self, server: Server, doc: str) -> None:
        self.server, self.doc = server, doc
        self.ann = Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True)
        self.peers = [self.ann]
        try:
            add(self.ann, BEN, BEN_PW, "editor")
            add(self.ann, VERA, VERA_PW, "viewer")
        except BaseException:
            self.close()
            raise

    def join(self, user: str, password: str) -> Peer:
        """A window of ``user`` in the document, closed with the others."""
        peer = Peer(self.server, doc=self.doc, user=user, password=password)
        self.peers.append(peer)
        return peer

    def close(self) -> None:
        """Closes every window opened on the document (a window closed already stays closed)."""
        for peer in self.peers:
            peer.close()
