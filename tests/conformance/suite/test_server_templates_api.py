# Ported from packages/claudia-server/tests/test_server_templates_api.py at 52af93e (D3017)
"""Templates over HTTP: the list and a new presentation from a template (E10.4, E10.22), and Server settings ▸ Templates
(D1537, D1538). Administrators only for the settings; check first, then add."""


# -- the list and a new presentation ----------------------------------------------------------------------------------


def test_the_list_says_the_built_in_template_in_the_language_asked(http):
    (basic,) = http.get("/api/templates", params={"locale": "en"}).json()["templates"]
    assert (basic["id"], basic["name"], basic["builtin"]) == ("basic", "Basic", True)


def test_an_unknown_template_is_not_found(http):
    assert http.post("/api/templates/nothing/upload").status_code == 404


# -- Server settings ▸ Templates --------------------------------------------------------------------------------------


def test_only_an_administrator_sees_or_changes_the_templates(http):
    assert http.get("/api/admin/templates").status_code == 401
    assert http.post("/api/admin/templates", content=b"not a template either").status_code == 401
    assert http.delete("/api/admin/templates/conference-talk").status_code == 401
