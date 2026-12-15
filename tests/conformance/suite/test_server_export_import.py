# Ported from packages/claudia-server/tests/test_server_export_import.py at 52af93e (D3017)
"""An unencrypted export comes back in as a new document (D1272, E2.9): export from one document, upload the zip,
make a new document of it, and compare."""

import base64

from claudia_document_file import write_export

from listings import listed
from peer import Peer
from people import ANN, ANN_PW, BEN, BEN_PW
from uploads import importing, upload, uploaded, used_up


def _workbook_export(server, doc):
    """The export of a new workbook ``doc`` with two cells typed in, and the workbook's state as it was exported."""
    peer = Peer(server, doc=doc, user=ANN, password=ANN_PW, app="computes", create=True)
    cells = [{"row": 0, "col": 0, "input": "99"}, {"row": 1, "col": 0, "input": "=A1*2"}]
    peer.ok("set_cells", {"sheet": "s1", "cells": cells})
    data = base64.b64decode(peer.ok("export_claudia", {})["data"])
    state = peer.ok("snapshot", None)["state"]
    peer.close()
    return data, state


def _imported(server, doc, token):
    """Bertram in a new workbook ``doc`` made of the upload ``token``; the hello may be refused."""
    return importing(server, doc, token, user=BEN, password=BEN_PW)


def test_the_zip_is_recognised_and_says_what_it_is(server, doc, http):
    data, _ = _workbook_export(server, doc)
    answer = upload(http, data, name="source.claudia-export.zip").json()
    assert answer["format"] == "claudia-export" and answer["kind"] == "Claudia export"
    assert answer["app"] == "computes" and answer["hosted"]
    used_up(server, f"{doc}-copy", answer["upload"])


def test_the_upload_says_who_made_the_export_and_when(server, doc, http):
    data, _ = _workbook_export(server, doc)
    answer = upload(http, data, name="source.claudia-export.zip").json()
    assert answer["made_by"] and answer["made_at"].startswith("20")
    used_up(server, f"{doc}-copy", answer["upload"])


def test_the_upload_says_whether_the_export_brings_a_history(server, doc, http):
    """D2005: only then may the dialog say that the names in it stay as text."""
    data, _ = _workbook_export(server, doc)
    without = upload(http, data).json()
    assert without["with_history"] is False
    with_history = write_export(
        "computes", 1, {}, exporter="x", exported_at="2026-11-19T10:00:00Z", history=[], chat=[]
    )
    assert upload(http, with_history).json()["with_history"] is True
    used_up(server, f"{doc}-copy", without["upload"])


def test_an_import_makes_a_new_document_with_the_identical_state(server, doc, http):
    data, state = _workbook_export(server, doc)
    token = uploaded(http, data, name="source.claudia-export.zip")
    peer = _imported(server, f"{doc}-copy", token)
    welcome = peer.hello
    assert welcome["ok"], welcome
    imported = welcome["result"]["imported"]
    assert imported["format"] == "claudia-export" and imported["kept"] is False
    assert [step["kind"] for step in peer.ok("log", {})] == ["core.Import"]
    assert peer.ok("snapshot", None)["state"] == state
    assert peer.request("ping", None)["ok"]
    peer.close()


def test_the_one_who_imports_is_the_author_of_the_import_and_not_the_exporter(server, doc, http):
    data, _ = _workbook_export(server, doc)
    token = uploaded(http, data)
    peer = _imported(server, f"{doc}-copy", token)
    assert peer.hello["ok"], peer.hello
    assert {step["author"] for step in peer.ok("log", {})} == {BEN}
    peer.close()


def test_an_export_of_another_shape_of_state_is_refused_and_nothing_is_made(server, doc, http):
    wrong = write_export("computes", 999, {"sheets": []}, exporter="x", exported_at="2026-11-19T10:00:00Z")
    token = uploaded(http, wrong)
    peer = _imported(server, doc, token)
    assert not peer.hello["ok"]
    peer.close()
    assert not listed(http, doc, app="computes")


def test_a_damaged_export_is_refused_at_the_upload(server, doc, http):
    data, _ = _workbook_export(server, doc)
    broken = data[: len(data) // 2]
    assert upload(http, broken).status_code == 415


def test_importing_an_owners_export_adds_one_note_with_who_did_what(server, doc, http):
    """PROC-37, D2005: the history and the chat of an owner's export come in as one read-only note of the import step,
    text only: who did what and said what, and when. A private message stays out; nothing becomes an undo step."""
    peer = Peer(server, doc=doc, user=ANN, password=ANN_PW, app="computes", create=True)
    peer.ok("set_cells", {"sheet": "s1", "cells": [{"row": 0, "col": 0, "input": "99"}]})
    assert peer.request("chat", {"text": "A1 is the budget"})["ok"]
    assert peer.request("chat", {"text": f"@{ANN} only for me"})["ok"]
    shown = peer.ok("log", {})  # what the original's history panel says
    data = base64.b64decode(peer.ok("export_claudia", {"include_history": True})["data"])
    peer.close()
    token = uploaded(http, data)
    peer = _imported(server, f"{doc}-copy", token)
    assert peer.hello["ok"], peer.hello
    steps = peer.ok("log", {})
    undo = peer.ok("history", {})
    peer.close()
    assert [step["kind"] for step in steps] == ["core.Import"]
    said = [(line["who"], line["what"], line["said"]) for line in steps[0]["original"]]
    assert (ANN, shown[-1]["summary"], False) in said
    assert (ANN, "A1 is the budget", True) in said
    assert not any("only for me" in what for _, what, _ in said)
    assert [line["when"] for line in steps[0]["original"]] == sorted(line["when"] for line in steps[0]["original"])
    assert undo["can_undo"] is False
