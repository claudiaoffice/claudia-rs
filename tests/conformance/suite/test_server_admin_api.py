# Ported from packages/claudia-server/tests/test_server_admin_api.py at 52af93e (D3017)
"""``/api/admin/*``: the settings pages' own API, signed in to separately from any document."""


def test_every_route_but_status_setup_and_login_needs_a_session(http):
    assert http.get("/api/admin/me").status_code == 401
    assert http.get("/api/admin/admins").status_code == 401
    assert http.get("/api/admin/settings").status_code == 401
    response = http.get("/api/admin/me")
    assert response.headers["www-authenticate"] == "Bearer"
