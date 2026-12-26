// The file of an open document is deleted or replaced (E18.13, Taiga task 1213) for design/connection-indicator.penpot: the
// screen over the document's window (LostFileScreen.vue), agreed by the owner on 2026-12-25.
import { board, instance, pick, rect, text } from './model.mjs'
import { topBar, WINDOW } from './connection.mjs'

const button = (lib, Kind, content) => instance(pick(lib.button, { Kind, Size: 'regular', State: 'default' }), { edit: { label: { content } } })

function situation(lib, c, { title, note, says, words, ways }) {
  const lines = [0.9, 0.72, 0.99, 0.84, 0.95, 0.6]
  return board(
    title,
    { w: WINDOW.w, h: 'auto', layout: 'column', gap: 'space.14' },
    board('what', { w: 'fill', h: 'auto', layout: 'column', gap: 'space.4' }, text('title', title, { style: 'panel-title', color: 'color.text', w: 'fill' }), text('note', note, { style: 'control', color: 'color.muted', w: 'fill' })),
    board(
      'Window',
      { w: WINDOW.w, h: WINDOW.h, clip: true, radius: 'radius.row', fill: 'color.page', stroke: { color: 'color.line', width: 'border.1' } },
      board('Page', { x: 40, y: 76, w: WINDOW.w - 80, h: WINDOW.h - 76, fill: 'color.surface' }, ...lines.map((part, i) => rect('line', { x: 32, y: 32 + i * 24, w: 460 * part, h: 7, radius: 'radius.mark', fill: 'color.faint' }))),
      topBar(lib, c, [['Ana', 'top bar']], true),
      rect('veil', { x: 0, y: 0, w: WINDOW.w, h: WINDOW.h, fill: 'color.page', opacity: 0.92 }),
      board(
        'Screen',
        { x: 50, y: 118, w: WINDOW.w - 100, h: 'auto', layout: 'column', align: 'center', gap: 'space.12' },
        text('title', says, { style: 'dialog-title', color: 'color.text', w: 'fill', align: 'center' }),
        ...words.map((sentence) => text('says', sentence, { style: 'body', color: 'color.text', w: 'fill', align: 'center' })),
        board('ways', { w: 'auto', h: 'auto', layout: 'row', gap: 'space.10' }, ...ways.map(([Kind, content]) => button(lib, Kind, content))),
      ),
    ),
  )
}

/** The board the owner agreed on 2026-12-25: three situations. */
export function lostFileBoard(lib, c) {
  const replaced = {
    says: 'The file of “Thesis” was replaced',
    words: ['Another file was put in its place, so you can’t type any further. claudia has not changed that file.', 'What you wrote may be missing in it. You can copy the text from here.'],
  }
  const row = (name, ...kids) => board(name, { w: 'fill', h: 'auto', layout: 'row', gap: 'space.40' }, ...kids)
  const show = (o) => situation(lib, c, o)
  return board(
    'The file of an open document goes away',
    { w: 2 * WINDOW.w + 3 * 40, h: 'auto', layout: 'column', gap: 'space.40', pad: 'space.40', fill: 'color.surface' },
    board(
      'head',
      { w: 'fill', h: 'auto', layout: 'column', gap: 'space.8' },
      text('title', 'The file of an open document is deleted or replaced', { style: 'dialog-title', color: 'color.text', w: 'fill' }),
      text('note', 'E18.13, task 1213. “Thesis” is open, and Ana changes its file in Documents/Claudia. If she only renames it, she goes on typing and sees nothing of this.', { style: 'body', color: 'color.muted', w: 'fill' }),
    ),
    row(
      'gone',
      show({
        title: '1  Deleted, or moved to another folder',
        note: 'Her window may hold the last copy of the text, so she can copy it.',
        says: 'The file of “Thesis” is gone',
        words: ['It was deleted or moved to another folder, so you can’t type any further.', 'To go on, put the file back where it was and open “Thesis” again. If you no longer have it, copy the text from here.'],
        ways: [['default', 'Copy the text'], ['primary', 'Back to the documents']],
      }),
      show({ ...replaced, title: '2  Replaced by another file of the document, such as a backup', note: 'She sees nothing of the new file before she asks for it.', ways: [['default', 'Copy the text'], ['default', 'Back to the documents'], ['primary', 'Open the new file']] }),
    ),
    row('other', show({ ...replaced, title: '3  Replaced by the file of another document', note: '“Thesis” has no file any more, so there is no new one to open.', ways: [['default', 'Copy the text'], ['primary', 'Back to the documents']] })),
  )
}
