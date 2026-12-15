# Ported from packages/claudia-server/tests/test_server_people_changes.py at 52af93e (D3017)
"""Changing a role and removing a person in an open document, with the keys renewed (E2.3, D1263, D1274)."""

import json

import pytest

from peer import refused
from people import ANN, BEN, BEN_PW, VERA, VERA_PW


@pytest.fixture
def world(world):
    """The shared document with a line of chat in it from before the change."""
    world.ann.ok("chat", {"text": "before the change"})
    return world


def _events(peer, kind):
    return [f for f in peer.pushed if f.get("event") == "ephemeral" and f["data"]["kind"] == kind]


def _say(peer, text):
    return peer.request("chat", {"text": text})


# --- changing a role -----------------------------------------------------------------------------------------------


def test_an_owner_lowers_an_editor_and_says_that_keys_were_renewed(world):
    ann = world.ann
    world.join(BEN, BEN_PW)
    answer = ann.request("change_role", {"name": BEN, "role": "viewer"})
    assert answer["ok"], answer
    assert answer["result"] == {"user": BEN, "role": "viewer", "renewed": True}


def test_the_lowered_persons_open_window_has_the_new_role_at_once(world):
    ann = world.ann
    ben = world.join(BEN, BEN_PW)
    assert _say(ben, "still an editor")["ok"]
    ann.request("change_role", {"name": BEN, "role": "viewer"})
    again = _say(ben, "now a viewer")
    assert not again["ok"] and again["error"]["code"] == "forbidden"
    assert _events(ben, "role_changed")
    history = ben.request("history")  # a viewer is shown nothing of the history (D1261)
    assert not history["ok"]


def test_a_raised_viewers_open_window_may_write_at_once_and_no_keys_were_renewed(world):
    ann = world.ann
    vera = world.join(VERA, VERA_PW)
    assert not _say(vera, "nope")["ok"]
    answer = ann.request("change_role", {"name": VERA, "role": "editor"})
    assert answer["result"]["renewed"] is False
    assert _say(vera, "now I may")["ok"]


def test_somebody_who_was_away_logs_in_after_the_renewal(world):
    ann = world.ann
    ann.request("change_role", {"name": BEN, "role": "viewer"})
    vera = world.join(VERA, VERA_PW)  # a viewer who stays: she had a letter
    assert vera.hello["result"]["role"] == "viewer"
    ben = world.join(BEN, BEN_PW)
    assert ben.hello["result"]["role"] == "viewer"


def test_only_an_owner_changes_roles_and_removes_people(world):
    ben = world.join(BEN, BEN_PW)
    for method, params in (("change_role", {"name": VERA, "role": "editor"}), ("remove_person", {"name": VERA})):
        answer = ben.request(method, params)
        assert not answer["ok"] and answer["error"]["code"] == "forbidden"


def test_an_owner_is_not_changed_here(world):
    ann = world.ann
    for method, params in (("change_role", {"name": ANN, "role": "viewer"}), ("remove_person", {"name": ANN})):
        answer = ann.request(method, params)
        assert not answer["ok"] and answer["error"]["code"] == "command_error"


def test_a_role_must_be_editor_or_viewer(world):
    ann = world.ann
    answer = ann.request("change_role", {"name": BEN, "role": "owner"})
    assert not answer["ok"] and answer["error"]["code"] == "bad_request"


def test_somebody_who_is_not_here_is_a_sentence(world):
    ann = world.ann
    calls = (("change_role", {"name": "Nobody", "role": "editor"}), ("remove_person", {"name": "Nobody"}))
    for method, params in calls:
        answer = ann.request(method, params)
        assert not answer["ok"] and "Nobody" in answer["error"]["message"]


# --- removing a person ---------------------------------------------------------------------------------------------


def test_a_removed_person_cannot_log_in_again_and_her_open_window_answers_nothing_more(world):
    ann = world.ann
    ben = world.join(BEN, BEN_PW)
    answer = ann.request("remove_person", {"name": BEN})
    assert answer["ok"] and answer["result"] == {"user": BEN}
    answer_later = _say(ben, "am I still here?")
    assert not answer_later["ok"] and answer_later["error"]["code"] == "forbidden"
    assert _events(ben, "person_removed")  # she was told before her next request was refused
    assert [p["user"] for p in ann.request("roster")["result"]] == [ANN, VERA]
    assert refused(world.server, doc=world.doc, user=BEN, password=BEN_PW) == (4401, "unauthorized")


def test_everybody_else_stays_connected_and_is_told(world):
    ann = world.ann
    vera = world.join(VERA, VERA_PW)
    ann.request("remove_person", {"name": BEN})
    roster = vera.request("roster")
    assert roster["ok"] and BEN not in [p["user"] for p in roster["result"]]
    assert _events(vera, "person_removed")  # a viewer is told names too (D1261)


def test_what_the_wire_sends_names_nobody_who_may_not_read_it(world):
    ann = world.ann
    vera = world.join(VERA, VERA_PW)
    ann.request("change_role", {"name": BEN, "role": "viewer"})
    ann.request("chat", {"text": "x"})
    vera.request("ping")  # what was sent to her meanwhile arrives in front of the answer
    assert all("before the change" not in json.dumps(f) for f in vera.pushed)
