# Ported from packages/claudia-server/tests/test_server_audit.py at 52af93e (D3017)
"""What leaves the document is recorded (E2.9, D1271) and the unencrypted export (D1270), on the server."""

import base64
import json

import pytest

from people import ANN, ANN_PW, BEN, BEN_PW, VERA, VERA_PW
from uploads import unzipped
from windows import heard


@pytest.fixture
def world(world):
    """The shared document with a line of chat in it."""
    world.ann.ok("chat", {"text": "a-private-remark"})
    return world


def _exported(peer, **params):
    result = peer.ok("export_claudia", params)
    return result, base64.b64decode(result["data"])


def test_a_new_document_has_nothing_recorded(world):
    ann = world.ann
    assert ann.ok("audit_log") == []


def test_an_unencrypted_export_is_a_zip_with_the_content_and_is_recorded_for_the_one_who_made_it(world):
    doc, ann = world.doc, world.ann
    result, data = _exported(ann)
    assert result["format"] == "claudia-unencrypted" and result["parts"] == ["content"]
    assert result["filename"] == f"{doc}.claudia-export.zip"
    assert json.loads(unzipped(data)["export.json"])["app"] == "composes"
    row = ann.ok("audit_log")[0]
    assert (row["kind"], row["who"], row["format"], row["parts"]) == ("export", ANN, "claudia-unencrypted", ["content"])


def test_an_owner_can_include_history_and_chat_and_they_are_in_the_file_and_the_record(world):
    ann = world.ann
    result, data = _exported(ann, include_history=True)
    assert result["parts"] == ["content", "history", "chat"]
    parts = unzipped(data)
    assert "history.jsonl" in parts and "chat.jsonl" in parts
    assert any(b"a-private-remark" in line for line in parts["chat.jsonl"].splitlines())
    assert ann.ok("audit_log")[0]["parts"] == ["content", "history", "chat"]


def test_an_editor_may_export_the_content_but_not_the_history(world):
    ben = world.join(BEN, BEN_PW)
    assert _exported(ben)[0]["parts"] == ["content"]
    refused = ben.request("export_claudia", {"include_history": True})
    assert not refused["ok"] and refused["error"]["code"] == "forbidden"
    assert [row["who"] for row in ben.ok("audit_log")] == [BEN]


def test_a_viewer_may_export_the_content_and_it_is_recorded_under_her_name(world):
    vera = world.join(VERA, VERA_PW)
    assert _exported(vera)[0]["parts"] == ["content"]
    refused = vera.request("export_claudia", {"include_history": True})
    assert not refused["ok"] and refused["error"]["code"] == "forbidden"


def test_a_viewer_cannot_read_the_record(world):
    ann = world.ann
    vera = world.join(VERA, VERA_PW)
    _exported(vera)
    answer = vera.request("audit_log")
    assert not answer["ok"] and answer["error"]["code"] == "forbidden"
    assert len(ann.ok("audit_log")) == 1


def test_an_office_export_is_recorded_too(world):
    ann = world.ann
    ann.request("export_content")
    assert [(r["kind"], r["format"]) for r in ann.ok("audit_log")] == [("export", "claudia-export 1")]


def test_a_print_and_a_pdf_are_recorded_with_the_name_of_the_connection(world):
    ann = world.ann
    vera = world.join(VERA, VERA_PW)
    assert vera.request("report_output", {"kind": "print", "format": "print", "pages": 4})["ok"]
    assert vera.request("report_output", {"kind": "pdf", "format": "pdf", "pages": 4})["ok"]
    got = ann.ok("audit_log")
    assert [(r["kind"], r["who"], r["pages"]) for r in got] == [("print", VERA, 4), ("pdf", VERA, 4)]


def test_who_cannot_be_chosen_by_the_client(world):
    ann = world.ann
    vera = world.join(VERA, VERA_PW)
    answer = vera.request("report_output", {"kind": "pdf", "format": "pdf", "pages": 1, "who": ANN})
    assert not answer["ok"] and answer["error"]["code"] == "bad_request"
    assert ann.ok("audit_log") == []


@pytest.mark.parametrize(
    "params",
    [
        {"kind": "copy", "format": "pdf", "pages": 1},
        {"kind": "pdf", "format": "", "pages": 1},
        {"kind": "pdf", "format": "pdf", "pages": -1},
        {"kind": "pdf", "format": "x" * 41, "pages": 1},
    ],
)
def test_a_report_that_is_not_one_is_refused_and_not_recorded(world, params):
    ann = world.ann
    answer = ann.request("report_output", params)
    assert not answer["ok"] and answer["error"]["code"] == "bad_request"
    assert ann.ok("audit_log") == []


def test_reports_are_limited_per_person_so_a_script_cannot_fill_the_file(world):
    ann = world.ann
    results = [ann.request("report_output", {"kind": "pdf", "format": "pdf", "pages": 1}) for _ in range(25)]
    assert [r["ok"] for r in results].count(True) == 20
    assert results[-1]["error"]["code"] == "too_many"
    assert len(ann.ok("audit_log")) == 20


def test_the_record_survives_a_packing_and_a_reopen(world):
    ann = world.ann
    _exported(ann)
    ann.request("chat", {"text": "more"})
    ann.close()
    ann2 = world.join(ANN, ANN_PW)
    assert len(ann2.ok("audit_log")) == 1


def test_the_other_windows_of_owners_and_editors_hear_of_it_but_a_viewer_does_not(world):
    ann = world.ann
    ben = world.join(BEN, BEN_PW)
    vera = world.join(VERA, VERA_PW)
    _exported(ann)
    assert len(heard(ben, "audit_recorded")) == 1
    assert heard(vera, "audit_recorded") == []


def test_the_export_zip_has_no_people_and_no_keys(world):
    ann = world.ann
    _, data = _exported(ann, include_history=True)
    parts = unzipped(data)
    text = b"".join(parts.values())
    assert not {"slots.json", "people.bin", "manifest.json"} & set(parts)
    assert b"Correct-Horse" not in text and b"scrypt" not in text and b"argon" not in text
    assert json.loads(parts["export.json"])["exporter"] == ANN
