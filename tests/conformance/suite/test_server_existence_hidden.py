# Ported from packages/claudia-server/tests/test_server_existence_hidden.py at 52af93e (D3017)
"""SEC-40: a server that does not list its documents does not tell a hello that brings a file whether its name is
taken, unless it comes from a person of that document. It answered "is here already" before any password was checked
and counted no failed login, so that even someone who may not make documents could try names. A server that lists its
documents shows the names anyway, and still tells everyone.
"""

from people import VERA, VERA_PW
from uploads import office_file, uploaded
from windows import answer


def test_a_server_that_lists_its_documents_tells_anyone_the_name_is_taken_and_counts_no_failed_login(server, doc, http):
    assert answer(server, doc, app="computes", create=True)["ok"]
    token = uploaded(http, office_file("xlsx"))
    stranger = {"user": VERA, "password": VERA_PW, "create": True, "upload": token}
    answers = [answer(server, doc, app="computes", **stranger)["error"] for _ in range(5)]
    assert all("here already" in refusal["message"] for refusal in answers)
