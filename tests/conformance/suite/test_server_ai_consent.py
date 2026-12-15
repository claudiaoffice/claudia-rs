# Ported from packages/claudia-server/tests/test_server_ai_consent.py at 52af93e (D3017)
"""The owners' consent to a remote AI provider, in a live document (E7.11, D264).

Off by default; only owners change it; everybody in the document can read it; it is kept in the document file, so a
restart does not lose it and the administrator cannot give it. A server that keeps no files has none: always off.
"""

import pytest

from people import ANN, BEN, BEN_PW, VERA, VERA_PW
from windows import heard


def _allow(peer, allowed=True):
    return peer.request("set_ai_consent", {"allowed": allowed})


def test_nothing_is_allowed_until_an_owner_says_so_and_everybody_can_read_that(world):
    ann = world.ann
    for peer in (ann, world.join(BEN, BEN_PW), world.join(VERA, VERA_PW)):
        assert peer.ok("ai_consent") == {
            "provider": "claude",
            "allowed": False,
            "by": None,
            "at": None,
            "owners": [ANN],
            "history": [],
            # Changed for the standard server: it runs the scripted AI stand-in, where the source's server had no ai
            # and answered None.
            "answering": {"provider": "stand-in", "label": "Scripted stand-in", "remote": False, "note": ""},
            "offered": False,
        }


def test_an_owner_allows_claude_and_the_record_says_who_and_when(world):
    ann = world.ann
    answer = _allow(ann)
    assert answer["ok"] and answer["result"]["allowed"] is True and answer["result"]["by"] == ANN
    for peer in (ann, world.join(VERA, VERA_PW)):
        seen = peer.ok("ai_consent")
        assert seen["allowed"] is True and seen["by"] == ANN and seen["at"].endswith("Z")
        assert [(h["allowed"], h["who"]) for h in seen["history"]] == [(True, ANN)]


def test_an_owner_withdraws_it_again_and_both_decisions_stay_in_the_list(world):
    ann = world.ann
    _allow(ann)
    answer = _allow(ann, allowed=False)
    assert answer["result"]["allowed"] is False
    assert [h["allowed"] for h in ann.ok("ai_consent")["history"]] == [True, False]


def test_saying_the_same_again_records_nothing_new(world):
    ann = world.ann
    _allow(ann)
    _allow(ann)
    _allow(ann, allowed=False)
    _allow(ann, allowed=False)
    assert [h["allowed"] for h in ann.ok("ai_consent")["history"]] == [True, False]


def test_withdrawing_what_was_never_allowed_records_nothing(world):
    ann = world.ann
    _allow(ann, allowed=False)
    assert ann.ok("ai_consent")["history"] == []


@pytest.mark.parametrize(("user", "password"), [(BEN, BEN_PW), (VERA, VERA_PW)])
def test_an_editor_or_a_viewer_cannot_change_it_and_nothing_is_recorded(world, user, password):
    ann = world.ann
    answer = _allow(world.join(user, password))
    assert answer["ok"] is False and answer["error"]["code"] == "forbidden"
    assert ann.ok("ai_consent")["allowed"] is False and ann.ok("ai_consent")["history"] == []


def test_an_editor_is_told_that_only_the_owner_decides(world):
    """One owner per document (D1499): the refusal says "the owner", not "the owners"."""
    answer = _allow(world.join(BEN, BEN_PW))
    assert answer["error"]["message"] == "only the owner of a document decides whether Claude may be asked here"


def test_who_decided_is_the_account_and_never_what_a_client_says(world):
    ann = world.ann
    answer = ann.request("set_ai_consent", {"allowed": True, "who": "Somebody Else"})
    assert answer["ok"] is False and answer["error"]["code"] == "bad_request"
    assert ann.ok("ai_consent")["history"] == []


def test_the_other_windows_hear_of_it_a_viewer_too(world):
    ann = world.ann
    ben = world.join(BEN, BEN_PW)
    vera = world.join(VERA, VERA_PW)
    _allow(ann)
    for other in (ben, vera):
        (event,) = heard(other, "ai_consent_changed")
        assert event["sender"] == ANN and event["data"]["allowed"] is True and event["data"]["by"] == ANN


def test_a_consent_is_neither_history_nor_the_record_of_what_left_the_document(world):
    ann = world.ann
    before = ann.request("checkpoints")["result"]
    _allow(ann)
    assert ann.request("audit_log")["result"] == []
    assert ann.request("checkpoints")["result"] == before
    # Left out for a server by URL: the source also read the audit record from the document file on disk.
