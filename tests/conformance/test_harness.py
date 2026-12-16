"""The harness's own tests: the client, the fixtures and the stub, against the stub of protocol 4."""

import subprocess
import sys
from pathlib import Path

import pytest

from peer import Peer, Server, refused
from stub import STUB_PASSWORD, Stub

HARNESS = Path(__file__).parent
FIXTURES = HARNESS.parents[0] / "fixtures"
ANN = "Annabelle"
BEN = "Bertram"


@pytest.fixture
def run_suite(pytester, monkeypatch):
    """pytest with the plugin, in a process of its own, as it runs in CI."""
    monkeypatch.setenv("PYTHONPATH", str(HARNESS))
    return lambda *args: pytester.runpytest_subprocess("-p", "claudia_conformance", "-p", "no:cacheprovider", *args)


@pytest.fixture
def stub():
    with Stub() as running:
        yield running


@pytest.fixture
def four(stub):
    """The stub, as a client of protocol 4 sees it."""
    return Server(stub.url, protocol=4)


def test_a_peer_says_hello_in_the_servers_protocol_and_is_welcomed(four):
    peer = Peer(four, doc="plan", user=ANN, password=STUB_PASSWORD, create=True)
    assert peer.hello["ok"]
    assert peer.hello["result"]["protocol"] == 4
    assert peer.hello["result"]["user"] == ANN
    peer.close()


def test_a_request_gets_the_answer_with_its_own_id(four):
    peer = Peer(four, doc="plan", user=ANN, password=STUB_PASSWORD, create=True)
    answer = peer.request("ping")
    assert answer["ok"] and set(answer["result"]) == {"version", "branch"}
    peer.close()


def test_events_that_come_before_an_answer_are_kept_aside(four):
    ann = Peer(four, doc="plan", user=ANN, password=STUB_PASSWORD, create=True)
    ben = Peer(four, doc="plan", user=BEN, password=STUB_PASSWORD)
    ann.request("ping")
    assert [(frame["event"], frame["data"]["user"]) for frame in ann.pushed] == [("joined", BEN)]
    ben.close()
    ann.close()


def test_a_refused_hello_gives_the_close_code_and_the_error(four):
    assert refused(four, doc="plan", user=ANN, password="Wrong-Password-1") == (4401, "unauthorized")


def test_the_socket_of_a_document_is_reached_through_its_app(four):
    peer = Peer(four, app="computes", doc="sheet", user=ANN, password=STUB_PASSWORD, create=True)
    assert peer.hello["result"]["app"] == "computes"
    peer.close()


EXAMPLE = """
from peer import Peer
from stub import STUB_PASSWORD


def test_ping(server, doc):
    peer = Peer(server, doc=doc, user="Annabelle", password=STUB_PASSWORD, create=True)
    assert peer.request("ping")["ok"]
    peer.close()


def test_health(http):
    assert http.get("/api/health").status_code == 200
"""


def test_the_suite_runs_an_example_against_a_server_given_by_url(pytester, run_suite, stub):
    pytester.makepyfile(test_example=EXAMPLE)
    result = run_suite("--server-url", stub.url, "--protocol", "4")
    result.assert_outcomes(passed=2)


def test_the_suite_stops_with_a_reason_when_no_server_is_named(pytester, run_suite):
    pytester.makepyfile(test_example=EXAMPLE)
    result = run_suite()
    result.assert_outcomes(errors=2)
    result.stdout.fnmatch_lines(["*--server-url*"])


def test_every_test_gets_a_document_of_its_own(pytester, run_suite, stub):
    pytester.makepyfile(
        test_names="""
        seen = []

        def test_one(doc):
            seen.append(doc)

        def test_two(doc):
            seen.append(doc)
            assert len(set(seen)) == 2
        """
    )
    result = run_suite("--server-url", stub.url)
    result.assert_outcomes(passed=2)


PYTHON_EXAMPLE = """
from peer import Peer


def test_hello(server, doc, http):
    peer = Peer(server, doc=doc, user="Annabelle", password="Correct-Horse-9", create=True)
    assert peer.hello["result"]["protocol"] == 3
    peer.close()
    assert http.get("/api/health").status_code == 200
"""


def test_the_suite_starts_the_python_server_when_asked(pytester, run_suite):
    pytest.importorskip("claudia_server")
    pytester.makepyfile(test_example=PYTHON_EXAMPLE)
    result = run_suite("--python-server")
    result.assert_outcomes(passed=1)


def test_a_url_and_the_python_server_are_not_named_together(pytester, run_suite, stub):
    pytester.makepyfile(test_example=PYTHON_EXAMPLE)
    result = run_suite("--python-server", "--server-url", stub.url)
    result.assert_outcomes(errors=1)
    result.stdout.fnmatch_lines(["*either --server-url or --python-server*"])


def test_every_test_comes_from_an_address_of_its_own(pytester, run_suite, stub):
    pytester.makepyfile(
        test_addresses="""
        import ipaddress

        seen = []

        def test_one(server):
            seen.append(ipaddress.ip_address(server.address))

        def test_two(server):
            seen.append(ipaddress.ip_address(server.address))
            assert len(set(seen)) == 2
        """
    )
    result = run_suite("--server-url", stub.url)
    result.assert_outcomes(passed=2)


def test_the_sockets_and_http_of_a_test_say_its_address(pytester, run_suite, stub):
    pytester.makepyfile(test_example=EXAMPLE)
    result = run_suite("--server-url", stub.url, "--protocol", "4")
    result.assert_outcomes(passed=2)
    sockets, health = stub.forwarded_for["socket"], stub.forwarded_for["http"]
    assert len(sockets) == 1 and len(health) == 1 and None not in sockets + health


REFUSALS = """
from peer import Peer, refused

PASSWORD = "Correct-Horse-9"


def test_refused_logins_until_the_server_makes_this_address_wait(server, doc):
    Peer(server, doc=doc, user="Annabelle", password=PASSWORD, create=True).close()
    codes = [refused(server, doc=doc, user="Annabelle", password="Wrong-Horse-1")[0] for _ in range(5)]
    assert codes == [4401, 4401, 4401, 4401, 4429]  # three are free; the fourth starts a wait


def test_a_login_of_the_next_test(server, doc):
    peer = Peer(server, doc=doc, user="Annabelle", password=PASSWORD, create=True)
    assert peer.hello["ok"], peer.hello
    peer.close()
"""


def test_refused_logins_of_one_test_do_not_hold_up_the_next(pytester, run_suite):
    pytest.importorskip("claudia_server")
    pytester.makepyfile(test_refusals=REFUSALS)
    result = run_suite("--python-server")
    result.assert_outcomes(passed=2)


def test_a_peer_says_more_in_hello_when_asked(stub, four):
    Peer(four, doc="plan", user=ANN, password=STUB_PASSWORD, create=True, upload="t-1", description="x").close()
    assert stub.hellos[-1]["upload"] == "t-1" and stub.hellos[-1]["description"] == "x"


def test_a_peer_used_as_a_block_closes_at_its_end(four):
    with Peer(four, doc="plan", user=ANN, password=STUB_PASSWORD, create=True) as ann:
        with Peer(four, doc="plan", user=BEN, password=STUB_PASSWORD):
            pass
        heard = [ann.receive()["event"], ann.receive()["event"]]
    assert heard == ["joined", "left"]


def test_ok_gives_the_result_of_a_request_that_must_succeed(four):
    with Peer(four, doc="plan", user=ANN, password=STUB_PASSWORD, create=True) as peer:
        assert set(peer.ok("ping")) == {"version", "branch"}
        with pytest.raises(AssertionError, match="unknown_method"):
            peer.ok("nothing_of_the_sort")


def test_the_mark_of_a_tests_key_risk_is_known(pytester, run_suite, stub):
    pytester.makepyfile(
        test_marked="""
        import pytest

        @pytest.mark.must_not_break("E3.17")
        def test_marked(server):
            pass
        """
    )
    result = run_suite("--server-url", stub.url, "-W", "error::pytest.PytestUnknownMarkWarning")
    result.assert_outcomes(passed=1)


@pytest.mark.parametrize("fmt", ["docx", "odt", "xlsx", "ods", "pptx", "odp"])
def test_the_suite_uploads_the_small_office_files_of_the_fixtures(monkeypatch, fmt):
    monkeypatch.syspath_prepend(str(HARNESS / "suite"))
    from uploads import office_file

    assert office_file(fmt) == (FIXTURES / "office" / f"small.{fmt}").read_bytes()


def test_the_suite_keeps_the_fonts_of_the_fixtures_padded_as_asked(monkeypatch):
    monkeypatch.syspath_prepend(str(HARNESS / "suite"))
    from fonts import font

    made = FIXTURES / "fonts" / "made"
    assert font() == (made / "SourceSerif4-0.ttf").read_bytes()
    assert font(fs_type=2) == (made / "SourceSerif4-2.ttf").read_bytes()
    assert font("Kept Sans") == (made / "KeptSans-0.ttf").read_bytes()
    assert font("Big 3", padding=5) == (made / "Big3-0.ttf").read_bytes() + b"\0" * 5


def test_the_suites_files_and_fonts_need_none_of_the_sources_packages():
    found = subprocess.run(
        [
            sys.executable,
            "-c",
            "import sys, fonts, uploads; print(sorted(m for m in sys.modules if m.startswith('claudia')))",
        ],
        cwd=HARNESS / "suite",
        env={"PYTHONPATH": str(HARNESS)},
        capture_output=True,
        text=True,
        check=True,
    )
    assert found.stdout.strip() == "[]"
