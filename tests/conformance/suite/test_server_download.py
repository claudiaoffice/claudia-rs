# Ported from packages/claudia-server/tests/test_server_download.py at 52af93e (D3017)
"""File ▸ Download: the sealed Claudia file of a document, for one person (D110, D1270, E2.12), on the server."""

import io
import json
import zipfile

import pytest
from claudia_document_file import unlock

from downloads import downloaded, saved
from people import ANN, ANN_PW, BEN, BEN_PW, VERA, VERA_PW


@pytest.fixture
def world(world):
    """The shared document (the source's was a ``ListModel``) with a line of chat in it."""
    world.ann.ok("chat", {"text": "a-line-for-the-history-tests"})
    return world


def _slots_of(data):
    return len(json.loads(zipfile.ZipFile(io.BytesIO(data)).read("slots.json"))["slots"])


def test_an_owner_downloads_the_whole_file_with_what_was_just_said_in_it(world, doc, tmp_path):
    ann = world.ann
    result, data = downloaded(ann, ANN_PW)
    ann.close()
    assert result["format"] == "claudia"
    assert result["content_type"] == "application/x-claudia-document"
    assert result["filename"] == f"{doc}.claudia"
    assert _slots_of(data) == 3
    copy = saved(tmp_path, data, f"{doc}.claudia")
    unlocked = unlock(copy, ANN, ANN_PW)
    assert unlocked is not None and unlocked.role == "owner"


def test_an_editor_gets_a_file_that_only_her_own_password_opens(world, doc, tmp_path):
    ann = world.ann
    ben = world.join(BEN, BEN_PW)
    _, data = downloaded(ben, BEN_PW)
    ben.close()
    ann.close()
    copy = saved(tmp_path, data, f"{doc}.claudia")
    assert _slots_of(data) == 1
    assert unlock(copy, BEN, BEN_PW) is not None
    assert unlock(copy, ANN, ANN_PW) is None


def test_a_viewer_may_download_her_part(world, doc, tmp_path):
    """A viewer can only be connected while an editor holds the document open (E2.11 will change that)."""
    ann = world.ann
    vera = world.join(VERA, VERA_PW)
    result, data = downloaded(vera, VERA_PW)
    vera.close()
    ann.close()
    assert result["parts"] == ["content"]
    names = zipfile.ZipFile(io.BytesIO(data)).namelist()
    assert _slots_of(data) == 1
    assert not any(name.startswith(("history/", "chat/")) for name in names)
    assert "head.bin" not in names
    copy = saved(tmp_path, data, f"{doc}.claudia")
    assert unlock(copy, VERA, VERA_PW) is not None


def test_the_password_is_asked_again_and_a_wrong_one_gets_nothing(world):
    ann = world.ann
    answer = ann.request("download_claudia", {"password": "wrong-Pass-1"})
    ann.close()
    assert answer["error"]["code"] == "unauthorized"


def test_somebody_elses_password_is_not_yours(world):
    ann = world.ann
    ben = world.join(BEN, BEN_PW)
    answer = ben.request("download_claudia", {"password": ANN_PW})
    ben.close()
    ann.close()
    assert answer["error"]["code"] == "unauthorized"
