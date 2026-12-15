# Ported from packages/claudia-server/tests/test_server_kept_fonts_download.py at 52af93e (D3017)
"""A download carries the fonts a document keeps only while a style asks for them (E3.13 slice g, D1044): the file a
person takes home does not grow with every font that was ever tried. The document on the server keeps them all."""

import base64
import hashlib

from claudia_document_file import read_fonts, unlock

from downloads import downloaded, saved
from fonts import SERIF, font, keep
from peer import Peer
from people import ANN, ANN_PW


def _fonts_in_download(tmp_path, peer):
    _, data = downloaded(peer, ANN_PW)
    copy = saved(tmp_path, data, "plan.claudia")
    return set(read_fonts(copy, unlock(copy, ANN, ANN_PW).keys))


def _use(peer, family, style="body"):
    peer.ok("change_style", {"style": style, "set": {"font-family": family}})


def test_a_download_leaves_out_a_kept_font_no_style_asks_for_any_more(server, doc, tmp_path):
    ann = Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True)
    serif, sans = font(tmp_path), font(tmp_path, "Kept Sans")
    _use(ann, SERIF)
    # The source put the files beside the document in the server's process; a window keeps them as Add font… does.
    keep(ann, SERIF, serif)
    _use(ann, "Kept Sans", style="title")
    keep(ann, "Kept Sans", sans)
    assert _fonts_in_download(tmp_path, ann) == {hashlib.sha256(serif).hexdigest(), hashlib.sha256(sans).hexdigest()}
    _use(ann, "Fraunces", style="title")
    assert _fonts_in_download(tmp_path, ann) == {hashlib.sha256(serif).hexdigest()}
    sans_file = ann.ok("font_file", {"sha256": hashlib.sha256(sans).hexdigest()})
    # The source asked the store; a window asks for the file, which the document still keeps.
    assert base64.b64decode(sans_file["data"]) == sans, "the server's copy never shrinks by itself"
    ann.close()


def test_a_download_with_the_history_keeps_the_fonts_a_checkpoint_asked_for(server, doc, tmp_path):
    ann = Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True)
    serif = font(tmp_path)
    _use(ann, SERIF)
    keep(ann, SERIF, serif)
    assert ann.request("save_checkpoint", {"label": "Draft 1"})["ok"]
    _use(ann, "Fraunces")
    assert _fonts_in_download(tmp_path, ann) == {hashlib.sha256(serif).hexdigest()}
    ann.close()
