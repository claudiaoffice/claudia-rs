# Ported from packages/claudia-server/tests/test_server_scrapbook.py at 52af93e (D3017)
"""A person's scrapbook through the server (E16.8, D2122): kept in her private notes, read and changed by her windows
alone, refused to viewers and to stores without document files."""

import base64

from peer import Peer
from people import ANN, ANN_PW, BEN, BEN_PW, VERA, VERA_PW
from uploads import unzipped

SECRET = "the-merger-is-off-4711"
BLANK_GIF = bytes.fromhex("47494638396101000100800000c8c8c8c8c8c82c00000000010001000002024401003b")
"""A one-pixel grey GIF (``claudia_core.assets.BLANK_GIF`` of the source)."""


def _texts(answer) -> list[str]:
    return [note["text"] for note in answer["result"]["notes"]]


def test_a_new_person_starts_with_an_empty_scrapbook(server, doc):
    ann = Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True)
    assert ann.request("scrapbook")["result"] == {"notes": [], "folders": []}
    ann.close()


def test_notes_are_filed_into_folders_and_pinned(server, doc):
    ann = Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True)
    note = ann.request("scrapbook_jot", {"text": "Is 11 % weather-corrected?"})["result"]["notes"][0]
    assert note["folder"] is None and note["kind"] == "text" and note["made"].endswith("Z")
    folder = ann.request("scrapbook_make_folder", {"name": "Interviews"})["result"]["folders"][0]
    ann.request("scrapbook_file", {"note": note["id"], "folder": folder["id"]})
    pinned = ann.request("scrapbook_pin", {"note": note["id"], "element": "p-4-1", "quote": "fell by 11 %"})
    assert pinned["result"]["notes"][0]["folder"] == folder["id"]
    assert pinned["result"]["notes"][0]["pins"] == [{"element": "p-4-1", "quote": "fell by 11 %"}]
    unpinned = ann.request("scrapbook_unpin", {"note": note["id"], "element": "p-4-1", "quote": "fell by 11 %"})
    assert unpinned["result"]["notes"][0]["pins"] == []
    renamed = ann.request("scrapbook_rename_folder", {"folder": folder["id"], "name": "Talks"})
    assert renamed["result"]["folders"] == [{"id": folder["id"], "name": "Talks"}]
    back = ann.request("scrapbook_remove_folder", {"folder": folder["id"]})
    assert back["result"]["folders"] == [] and back["result"]["notes"][0]["folder"] is None
    edited = ann.request("scrapbook_edit", {"note": note["id"], "text": "Weather-corrected?"})
    assert _texts(edited) == ["Weather-corrected?"]
    assert ann.request("scrapbook_remove", {"note": note["id"]})["result"]["notes"] == []
    ann.close()


def test_an_image_note_answers_its_id_and_the_bytes_come_one_at_a_time(server, doc):
    ann = Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True)
    picture = base64.b64encode(BLANK_GIF).decode()
    added = ann.request("scrapbook_add_image", {"image": picture, "text": "Boiler room"})["result"]
    (note,) = added["notes"]
    assert note["kind"] == "image" and picture not in str(added)
    assert ann.request("scrapbook_image", {"image": note["image"]})["result"] == {"data": picture}
    assert ann.request("scrapbook_image", {"image": "0" * 64})["error"]["code"] == "command_error"
    ann.close()


def test_a_change_that_cannot_be_made_is_refused_in_words(server, doc):
    ann = Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True)
    assert ann.request("scrapbook_jot", {"text": "   "})["error"]["code"] == "command_error"
    assert ann.request("scrapbook_edit", {"note": "nowhere", "text": "x"})["error"]["code"] == "command_error"
    ann.close()


def test_a_viewer_has_no_scrapbook(world):
    vera = world.join(VERA, VERA_PW)
    assert vera.request("scrapbook")["error"]["code"] == "forbidden"
    assert vera.request("scrapbook_jot", {"text": "mine"})["error"]["code"] == "forbidden"


def test_two_windows_of_one_person_lose_none_of_each_others_notes(server, doc):
    first = Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True)
    second = Peer(server, doc=doc, user=ANN, password=ANN_PW)
    first.request("scrapbook_jot", {"text": "from the first"})
    second.request("scrapbook_jot", {"text": "from the second"})
    assert _texts(first.request("scrapbook")) == ["from the first", "from the second"]
    first.close()
    second.close()


def _notes_page(peer) -> tuple[str, str]:
    answer = peer.request("scrapbook_export")["result"]
    assert answer["content_type"] == "text/html"
    return base64.b64decode(answer["data"]).decode("utf-8"), answer["filename"]


def test_my_notes_export_as_one_page_by_folder_with_their_pictures(server, doc):
    ann = Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True)
    ann.request("scrapbook_jot", {"text": "In the inbox <b>as typed</b>"})
    folder = ann.request("scrapbook_make_folder", {"name": "Interviews"})["result"]["folders"][0]["id"]
    added = ann.request("scrapbook_add_image", {"image": base64.b64encode(BLANK_GIF).decode(), "text": "Boiler"})
    note = added["result"]["notes"][1]["id"]
    ann.request("scrapbook_file", {"note": note, "folder": folder})
    ann.request("scrapbook_pin", {"note": note, "element": "p-4-1", "quote": "fell by 11 %"})
    page, filename = _notes_page(ann)
    assert filename == f"{doc} – my private notes.html"
    assert "In the inbox &lt;b&gt;as typed&lt;/b&gt;" in page and "<b>as typed" not in page
    assert page.index("Inbox") < page.index("Interviews") < page.index("Boiler")
    assert "fell by 11 %" in page and "data:image/gif;base64," in page
    assert all(frame.get("event") != "audit_recorded" for frame in ann.pushed)
    ann.close()


def test_the_page_speaks_the_language_of_the_window(server, doc):
    with Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True, locale="de") as ann:
        page, filename = _notes_page(ann)
    assert filename == f"{doc} – meine privaten Notizen.html"
    assert '<html lang="de">' in page and "In Ihrer Sammelmappe sind keine Notizen." in page


def test_a_viewer_has_nothing_to_export(world):
    vera = world.join(VERA, VERA_PW)
    assert vera.request("scrapbook_export")["error"]["code"] == "forbidden"


def test_exporting_the_document_never_takes_anybodys_private_notes_along(world):
    ann, ben = world.ann, world.join(BEN, BEN_PW)
    ben.request("scrapbook_jot", {"text": SECRET})
    files = [ann.request("export_office", {"format": "odt"}), ben.request("export_office", {"format": "docx"})]
    for answer in files:
        assert all(
            SECRET.encode() not in part for part in unzipped(base64.b64decode(answer["result"]["data"])).values()
        )


def test_marking_a_note_as_shared_is_seen_by_its_author_alone(world):
    """D1113, D2124: the window puts the copy into the text as an ordinary edit; the mark on the original is private."""
    ann, ben = world.ann, world.join(BEN, BEN_PW)
    note = ann.request("scrapbook_jot", {"text": SECRET})["result"]["notes"][0]
    assert note["shared"] is None
    ben.request("ping")  # what was pushed to him so far
    pushed = len(ben.pushed)
    (marked,) = ann.request("scrapbook_mark_shared", {"note": note["id"]})["result"]["notes"]
    assert marked["shared"] and marked["text"] == SECRET
    ben.request("ping")  # anything the mark pushed to him arrives before this answer
    assert ben.pushed[pushed:] == []
    assert ann.request("scrapbook_mark_shared", {"note": "gone"})["error"]["code"] == "command_error"
    ann.close()
    ben.close()
    # Changed for a server by URL: the source restarted the server here; a window opened again reads the mark back.
    with world.join(ANN, ANN_PW) as ann:
        assert ann.request("scrapbook")["result"]["notes"][0]["shared"] == marked["shared"]
