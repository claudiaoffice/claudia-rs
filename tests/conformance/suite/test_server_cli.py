# Ported from packages/claudia-server/tests/test_server_cli.py at 52af93e (D3017)
"""The command line: what the server it starts answers by default."""


def _status(http, host, path="/api/health"):
    """The status of a request to the server by the name ``host``."""
    return http.get(path, headers={"Host": host}).status_code


# ------------------------------------------------------------------------ SEC-01: the names a server answers to
def test_the_server_answers_only_to_this_computer_by_default(http):
    assert _status(http, "localhost:8765") == 200
    assert _status(http, "127.0.0.1:8765") == 200
    assert _status(http, "evil.example:8765") == 403


def test_no_secret_means_nothing_changes(http):
    assert http.get("/api/docs").status_code == 200
