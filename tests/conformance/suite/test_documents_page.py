# Ported from packages/claudia-server/tests/test_documents_page.py at 52af93e (D3017)
"""What the Documents page of the server settings is told (E3.15 S8.1, #892; specs/server/documents-page.feature):
what the server keeps (how many documents of each app, their size on disk, the free disk) and what runs now (each
document's process, the people in it, its memory and its deaths)."""


def test_only_an_administrator_is_told(http):
    assert http.get("/api/admin/documents/kept").status_code == 401
    assert http.get("/api/admin/documents/in-use").status_code == 401
