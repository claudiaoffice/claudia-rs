"""What the dialogs say about a person's private notes: steps of
``claudiaoffice-log/specs/document-file/private-notes-dialogs.feature`` (E16.8, D2123).

The scrapbook has no panel yet (E16.7), so a note is jotted, and a scrapbook read, through a WebSocket of the person's
own that her page opens with her name and password: the same requests the panel will send.
"""

from __future__ import annotations

from pathlib import Path

from conftest import Person, World, eventually
from live import hello_params
from pytest_bdd import given, parsers, scenarios, then, when
from test_my_role_and_delete import ben_opens, confirm_password, my_role

scenarios("../../../claudiaoffice-log/specs/document-file/private-notes-dialogs.feature")

DIALOG = ".modal"
NOTES_BOX = "[data-testid=private-notes-go]"

_ASK = """async ([doc, hello, method, params]) => {
  const scheme = location.protocol === 'https:' ? 'wss' : 'ws'
  const socket = new WebSocket(`${scheme}://${location.host}/api/docs/${encodeURIComponent(doc)}/ws`)
  const answers = new Map()
  let closed = null
  const answered = (id) => new Promise((resolve, reject) => {
    const until = Date.now() + 15000
    const look = () => {
      if (answers.has(id)) resolve(answers.get(id))
      else if (closed !== null) reject(new Error(`the socket closed (${closed}) before answer ${id}`))
      else if (Date.now() > until) reject(new Error(`no answer ${id} in 15 s`))
      else setTimeout(look, 20)
    }
    look()
  })
  socket.onmessage = (frame) => { const m = JSON.parse(frame.data); if (m.id !== undefined) answers.set(m.id, m) }
  socket.onclose = (event) => { closed = event.code }
  await new Promise((resolve, reject) => {
    socket.onopen = resolve
    socket.onerror = () => reject(new Error('no socket'))
  })
  socket.send(JSON.stringify({ id: 1, method: 'hello', params: hello }))
  const welcome = await answered(1)
  if (!welcome.ok) { socket.close(); return welcome }
  socket.send(JSON.stringify({ id: 2, method, params }))
  const answer = await answered(2)
  socket.close()
  return answer
}"""


def ask(person: Person, method: str, params: dict | None = None) -> dict:
    """``method`` asked by ``person`` through a connection of her own, as the scrapbook panel will ask it."""
    if not person.page.url.startswith(person.url):
        person.page.goto(person.url + "/" + person.query, wait_until="domcontentloaded")
    args = [person.document, hello_params(person.name.lower(), person.password), method, params or {}]
    answer = person.page.evaluate(_ASK, args)
    assert answer.get("ok"), answer
    return answer["result"]


def leave_dialog(person: Person):
    return person.page.locator(DIALOG)


# -- the document and its people ---------------------------------------------------------------------------------
@given("a new composes document in which I am Ann, an owner, and Ben is an editor")
def _with_ben(world: World):
    world.join("Ann").create()
    world.ann.share(world.join("Ben"), "editor")


@given("a new composes document in which I am Ann, an owner, and Vera is a viewer")
def _with_vera(world: World):
    world.join("Ann").create()
    world.ann.share(world.join("Vera"), "viewer")


@given(parsers.parse('Ben has jotted "{text}" into his scrapbook'))
def _ben_jotted(world: World, text: str):
    ask(world.people["Ben"], "scrapbook_jot", {"text": text})


# -- leaving -----------------------------------------------------------------------------------------------------
@when("Ben opens the document and chooses File ▸ Manage ▸ My Role… ▸ Leave the Document…")
def _ben_leave_dialog(world: World):
    my_role(ben_opens(world), "Leave the Document…")


@when("Vera opens the document and chooses File ▸ Manage ▸ My Role… ▸ Leave the Document…")
def _vera_leave_dialog(world: World):
    vera = world.people["Vera"]
    vera.open()
    vera.wait_until_open()
    my_role(vera, "Leave the Document…")


@then("Ben is told that his private notes in this document are deleted when he leaves")
def _ben_told(world: World):
    box = world.people["Ben"].page.locator(NOTES_BOX)
    eventually(lambda: _assert("are deleted when you leave" in box.inner_text(), box.inner_text()))


@then("Ben is offered to export his private notes first")
def _ben_offered(world: World):
    leave_dialog(world.people["Ben"]).get_by_role("button", name="Export my private notes…").wait_for()


@when("Ben presses Export my private notes")
def _ben_exports(world: World):
    world.download = _export(world.people["Ben"])


@then(parsers.parse('Ben gets a file that holds "{text}"'))
def _ben_has_file(world: World, text: str):
    assert text in Path(world.download).read_text(encoding="utf-8")


@then("Ben has not left the document yet")
def _ben_still_in(world: World):
    leave_dialog(world.people["Ben"]).locator("input[type=password]").wait_for()


@when("Ben exports his private notes and then leaves the document with his password")
def _ben_exports_and_leaves(world: World):
    ben = ben_opens(world)
    my_role(ben, "Leave the Document…")
    world.download = _export(ben)
    confirm_password(ben, "Leave document")


@then("Ben is back at the list of documents")
def _ben_at_the_list(world: World):
    world.people["Ben"].page.wait_for_selector("input[name=document]")


@then("when Ann adds Ben again, Ben's scrapbook is empty")
def _ben_again(world: World):
    ben = world.people["Ben"]
    world.ann.share(ben, "editor")
    assert ask(ben, "scrapbook")["notes"] == []


@then("Vera is not told anything about private notes")
def _vera_not_told(world: World):
    dialog = leave_dialog(world.people["Vera"])
    dialog.locator("input[type=password]").wait_for()
    assert dialog.locator(NOTES_BOX).count() == 0
    assert "private notes" not in dialog.inner_text()


# -- the recovery key --------------------------------------------------------------------------------------------
@when("Ben goes to open the document and presses I forgot my password")
def _ben_forgot(world: World):
    ben = world.people["Ben"]
    ben.page.goto(ben.url + "/" + ben.query, wait_until="domcontentloaded")
    ben.page.get_by_role("button", name="I forgot my password").click()


@then("Ben is told that the recovery key gives him a new password but not his private notes")
def _ben_told_recovery(world: World):
    said = world.people["Ben"].page.locator("[data-testid=recovery-loses-notes]")
    eventually(lambda: _assert("cannot open your private notes" in said.inner_text(), said.inner_text()))


@then("Ben is told that his scrapbook in this document starts empty again")
def _ben_told_empty(world: World):
    said = world.people["Ben"].page.locator("[data-testid=recovery-loses-notes]")
    assert "starts empty again" in said.inner_text()


# -- helpers -----------------------------------------------------------------------------------------------------
def _export(person: Person) -> str:
    with person.page.expect_download() as download:
        leave_dialog(person).get_by_role("button", name="Export my private notes…").click()
    return str(download.value.path())


def _assert(ok: bool, what) -> None:
    assert ok, what
