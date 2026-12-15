# Ported from packages/claudia-server/tests/test_server_membership.py at 52af93e (D3017)
"""Leaving a document, handing over its ownership, and deleting it for good (E2.3), on the server."""

from people import ANN, ANN_PW, BEN, BEN_PW, VERA, VERA_PW

# --- over the wire ---------------------------------------------------------------------------------------------


def test_the_roster_is_available_over_the_wire(world):
    ann = world.ann
    answer = ann.request("roster")
    ann.close()
    assert answer["ok"]
    assert [item["user"] for item in answer["result"]] == [ANN, BEN, VERA]


def test_leaving_over_the_wire_tells_the_others(world):
    ann = world.ann
    ben = world.join(BEN, BEN_PW)
    ann.receive()  # "joined", from Bertram's own connection just now
    answer = ben.request("leave", {"password": BEN_PW})
    assert answer["ok"] and answer["result"] == {"left": True}
    pushed = ann.receive()
    assert pushed["event"] == "ephemeral" and pushed["data"]["kind"] == "person_left"
    assert pushed["data"]["data"] == {"user": BEN}


def test_a_wrong_password_refuses_to_leave_over_the_wire(world):
    ben = world.join(BEN, BEN_PW)
    answer = ben.request("leave", {"password": "wrong-Pass-1"})
    assert answer["error"]["code"] == "unauthorized"


def test_proposing_and_accepting_ownership_over_the_wire(world):
    ann = world.ann
    ben = world.join(BEN, BEN_PW)
    proposed = ann.request("propose_owner", {"name": BEN, "password": ANN_PW})
    assert proposed["ok"] and proposed["result"] == {"proposed": BEN}
    accepted = ben.request("accept_owner", {"password": BEN_PW})
    assert accepted["ok"] and accepted["result"] == {"accepted": True}


def test_only_the_owner_may_propose_over_the_wire(world):
    ben = world.join(BEN, BEN_PW)
    answer = ben.request("propose_owner", {"name": ANN, "password": BEN_PW})
    assert answer["error"]["code"] == "forbidden"


def test_exporting_content_over_the_wire(world):
    ann = world.ann
    answer = ann.request("export_content")
    ann.close()
    assert answer["ok"]
    result = answer["result"]
    assert result["app"] == "composes"
    assert "state" in result and "exported_at" in result


# --- changing one's own password (D448) ------------------------------------------------------------------------------


def test_changing_the_password_over_the_wire(world):
    vera = world.join(VERA, VERA_PW)
    answer = vera.request("change_password", {"old_password": VERA_PW, "new_password": "Blue-Kettle-77"})
    assert answer["ok"] and answer["result"] == {"changed": True}
    assert (
        vera.request("change_password", {"old_password": VERA_PW, "new_password": "Green-Lamp-55"})["error"]["code"]
        == "unauthorized"
    )
    weak = vera.request("change_password", {"old_password": "Blue-Kettle-77", "new_password": "short"})
    assert weak["error"]["code"] == "command_error" and "characters" in weak["error"]["message"]
