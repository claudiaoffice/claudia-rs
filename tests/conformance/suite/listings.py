"""The server's list of documents, narrowed to a test's own: a shared server lists every test's documents."""

from __future__ import annotations

from typing import Any

import httpx


def mine(documents: list[dict[str, Any]], *doc_ids: str) -> list[dict[str, Any]]:
    """The entries of ``documents`` for ``doc_ids``, in the list's order."""
    return [entry for entry in documents if entry["id"] in doc_ids]


def listed(http: httpx.Client, *doc_ids: str, app: str | None = None) -> list[dict[str, Any]]:
    """The entries for ``doc_ids`` in the server's list (``/api/docs``), or in ``app``'s list, in the list's order."""
    path = "/api/docs" if app is None else f"/api/{app}/docs"
    return mine(http.get(path).json()["documents"], *doc_ids)


def entry(http: httpx.Client, doc_id: str, app: str | None = None) -> dict[str, Any]:
    """The one entry for ``doc_id`` in the server's list, or in ``app``'s list."""
    (found,) = listed(http, doc_id, app=app)
    return found
