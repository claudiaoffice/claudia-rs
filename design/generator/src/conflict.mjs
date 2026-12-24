// Several files of one document (E18.13, Taiga task 1212) for design/connection-indicator.penpot: the dialog that comes
// when the document is opened, over the front page as it is (OpenDialog.vue, DocumentList.vue), which does not change.
import { board, circle, component, instance, pick, rect, text, variantSet } from './model.mjs'
import { dialogShell } from './dialogs.mjs'
import { line, vector } from './library.mjs'

const PAGE = { w: 760, h: 720 }
const DIALOG = 500
const INNER = DIALOG - 2 * 26
const TEN = ['Thesis final.claudia · changed 2 h ago', 'Thesis from Ana.claudia · changed yesterday', 'Thesis.claudia · changed yesterday', 'Thesis (1).claudia · changed 12/19/2026', 'Thesis (2).claudia · changed 12/19/2026', 'Thesis old.claudia · changed 12/15/2026', 'Thesis backup.claudia · changed 12/11/2026', 'Thesis Nov.claudia · changed 11/30/2026', 'Thesis Oct.claudia · changed 10/29/2026', 'Thesis first.claudia · changed 10/2/2026']

const outline = (color = 'color.line-field') => ({ color, width: 'border.1' })

/** The parts of the dialog, and a row of the front page's list. `d` holds the parts all dialogs share. */
export function buildConflictLibrary(lib, d) {
  const f = {}

  // Files / Radio: a choice of one, as the browser draws it in the app's colour
  f.radio = variantSet(
    'Radio',
    'Files',
    { Checked: ['no', 'yes'] },
    ({ Checked }) => {
      const on = Checked === 'yes'
      return board('Radio', { w: 'size.check', h: 'size.check' }, circle('ring', { w: 'size.check', h: 'size.check', fill: 'color.surface', stroke: { color: on ? 'color.app' : 'color.line-field', width: on ? 'border.2' : 'border.1' } }), on ? circle('dot', { x: 4, y: 4, w: 8, h: 8, fill: 'color.app' }) : null)
    },
    { w: 400 },
  )

  // Files / Way on: one of the two answers, to merge the files or to go on with one of them
  const words = {
    merge: ['Merge both into one', 'What was written in any of them is kept'],
    'one file': ['Go on with one file', 'The other file is moved to the folder “Set aside” in Documents/Claudia. Nothing is deleted.'],
  }
  f.way = variantSet(
    'Way on',
    'Files',
    { Way: Object.keys(words), Chosen: ['no', 'yes'] },
    ({ Way, Chosen }) => {
      const on = Chosen === 'yes'
      const [name, says] = words[Way]
      return board(
        'Way on',
        { w: INNER, h: 'auto', layout: 'row', gap: 'space.10', pad: ['space.10', 'space.12'], radius: 'radius.row', fill: on ? 'color.app-soft' : 'color.surface', stroke: outline(on ? 'color.app' : undefined) },
        board('mark', { w: 'size.check', h: 20, layout: 'row', align: 'center' }, instance(pick(f.radio, { Checked: Chosen }), { nested: true })),
        board(
          'words',
          { w: 'fill', h: 'auto', layout: 'column', gap: 'space.1' },
          text('name', name, { style: 'button', color: 'color.text', w: 'fill' }),
          text('says', says, { style: 'hint', color: 'color.muted', w: 'fill' }),
          Way === 'merge' ? null : instance(pick(d.select, { Kind: 'panel' }), { nested: true, w: 'fill', m: ['space.8', 0, 0, 0], edit: { value: { content: 'Thesis.claudia · in use, changed 5 min ago' } } }),
        ),
      )
    },
    { w: 1000 },
  )

  // Files / File in the list: a line of the open list
  f.file = variantSet(
    'File in the list',
    'Files',
    { State: ['default', 'hover'] },
    ({ State }) => board('File in the list', { w: 380, h: 'auto', layout: 'row', pad: ['space.5', 'space.8'], radius: 'radius.chip', fill: State === 'hover' ? 'color.app-soft' : undefined }, text('file', TEN[0], { style: 'control', color: 'color.text', w: 'fill' })),
    { w: 900 },
  )

  // Files / Document: a row of the list on a server of one app (.doc.plain), without the app's icon
  f.document = variantSet(
    'Document',
    'Files',
    { State: ['default', 'chosen'] },
    ({ State }) =>
      board(
        'Document',
        { w: 280, h: 'auto', layout: 'column', gap: 'space.1', pad: ['space.9', 'space.13'], radius: 'radius.row', fill: State === 'chosen' ? 'color.app-soft' : undefined, stroke: outline(State === 'chosen' ? 'color.app' : undefined) },
        text('name', 'Thesis', { style: 'button', color: 'color.text', w: 'fill' }),
        text('meta', '5 min ago', { style: 'hint', color: 'color.muted', w: 'fill' }),
      ),
    { w: 700 },
  )

  // Files / Delete: the bin of a row (DocumentList.vue)
  f.bin = component(
    board('Delete', { w: 'size.row-action', h: 'size.row-action', layout: 'row', align: 'center', justify: 'center' }, board('icon', { w: 12, h: 14 }, vector('outline', 'M1 3h10M4.5 3V1.5h3V3M2.5 3l.7 9.5h5.6L9.5 3', 1, { stroke: line('color.muted', 1.4) }))),
    { name: 'Delete', path: 'Files' },
  )
  return f
}

const button = (lib, Kind, State, content, o = {}) => instance(pick(lib.button, { Kind, Size: 'regular', State }), { ...o, edit: { label: { content } } })

/** The front page without its sidebar, as it is today, on a device that has the text app only. */
function frontPage(lib, f, { user, documents }) {
  const act = (Glyph) => instance(pick(lib.rowAction, { Glyph, State: 'default' }), {})
  const field = (label, value, Trailing = 'none') => instance(pick(lib.field, { Value: 'filled', Trailing }), { w: 'fill', edit: { label: { content: label }, value: { content: value } } })
  const row = ([name, when], i) =>
    board(
      'document',
      { w: 'fill', h: 'auto', layout: 'column', gap: 'space.2' },
      board('line', { w: 'fill', h: 'auto', layout: 'row', align: 'center', gap: 'space.1' }, instance(pick(f.document, { State: i ? 'default' : 'chosen' }), { edit: { name: { content: name }, meta: { content: when } } }), act('info'), act('bookmark'), instance(f.bin, {})),
      instance(lib.summary, { w: 'fill' }),
    )
  return board(
    'Front page',
    { x: 0, y: 0, w: PAGE.w, h: PAGE.h, layout: 'column', pad: ['space.36', 'space.40', 'space.32', 'space.40'], fill: 'color.surface' },
    text('title', 'Write together.', { style: 'h1', color: 'color.text', m: [0, 0, 'space.8', 0] }),
    text('sub', 'Open a text, or start a new one. Everybody you invite writes in the same text, and so does the ai: it proposes, you decide.', { style: 'body', color: 'color.muted', w: 460, m: [0, 0, 'space.24', 0] }),
    board('tools', { w: 'fill', h: 'auto', layout: 'row', align: 'center', gap: 'space.12' }, instance(lib.search, { w: 'fill', edit: { placeholder: { content: 'Search Mine and Shared on this computer' } } }), button(lib, 'default', 'default', 'Open a File…')),
    text('drop', 'Word, Excel, PowerPoint, OpenDocument or Claudia, or drop one anywhere on this page.', { style: 'hint', color: 'color.muted', w: 'fill', align: 'right', m: ['space.6', 0, 'space.18', 0] }),
    board(
      'columns',
      { w: 'fill', h: 'auto', layout: 'row', gap: 'space.32' },
      board(
        'documents',
        { w: 360, h: 'auto', layout: 'column', gap: 'space.10' },
        text('mine', 'Mine · opened before', { style: 'h2', color: 'color.muted' }),
        text('hint', 'Nothing opened yet from this browser.', { style: 'hint', color: 'color.muted', w: 'fill', m: [0, 0, 'space.8', 0] }),
        text('here', 'On this server', { style: 'h2', color: 'color.muted' }),
        board('rows', { w: 'fill', h: 'auto', layout: 'column', gap: 'space.6' }, ...documents.map(row)),
      ),
      board(
        'form',
        { w: 288, h: 'auto', layout: 'column', gap: 'space.12' },
        field('Document', 'Thesis'),
        field('Your name', user),
        field('Password', '••••••••', 'eye'),
        button(lib, 'primary', 'default', 'Open', { m: ['space.4', 0, 0, 0] }),
        text('forgot', 'I forgot my password', { style: 'hint', color: 'color.app-text', underline: true }),
        rect('divider', { w: 'fill', h: 'border.1', fill: 'color.line' }),
        text('new', 'Or start a new one', { style: 'h3', color: 'color.text' }),
        button(lib, 'default', 'default', 'Create document', { w: 'fill' }),
        text('rules', 'A new document belongs to whoever creates it first. The password protects this document only (at least 8 characters, with a capital letter, a small letter and a digit).', { style: 'hint', color: 'color.muted', w: 'fill' }),
      ),
    ),
  )
}

/** The dialog. `all` files hold the document, `open` of them open with the person's name and password. */
function dialog(lib, d, f, { all, open = all, chosen, value, waits, at }) {
  const many = { 2: 'Two', 10: 'Ten' }[all]
  const need = open < all ? `You can open ${open} of them with your name and password; the others stay where they are.` : 'claudia needs one to work on.'
  const others = open === 2 ? 'The other file is' : `The other ${open - 1} files are`
  const way = (Way, edit) => instance(pick(f.way, { Way, Chosen: chosen === Way ? 'yes' : 'no' }), { edit })
  const shell = dialogShell(
    'Dialog',
    DIALOG,
    board('bar', { w: 'fill', h: 'auto', layout: 'row', align: 'center', gap: 'space.10' }, instance(d.grip, {}), text('title', `“Thesis” has ${all} files`, { style: 'dialog-title', color: 'color.text', w: 'fill' })),
    text('says', `${many} files in Documents/Claudia are copies of this document, and may differ. ${need}`, { style: 'body', color: 'color.text', w: 'fill' }),
    board(
      'ways',
      { w: 'fill', h: 'auto', layout: 'column', gap: 'space.8' },
      way('merge', { name: { content: open === 2 ? 'Merge both into one' : `Merge all ${open} into one` } }),
      way('one file', { says: { content: `${others} moved to the folder “Set aside” in Documents/Claudia. Nothing is deleted.` }, value: { content: value } }),
    ),
    board('buttons', { w: 'fill', h: 'auto', layout: 'row', gap: 'space.10' }, button(lib, 'primary', waits ? 'disabled' : 'default', 'Open'), button(lib, 'default', 'default', 'Cancel')),
  )
  return Object.assign(shell, { x: (PAGE.w - DIALOG) / 2, y: at })
}

const fileList = (f, files, y) =>
  board('Files', { x: (PAGE.w - DIALOG) / 2 + 64, y, w: 398, h: 'auto', layout: 'column', pad: 'space.6', radius: 'radius.dialog', fill: 'color.surface', stroke: outline(), shadow: 'shadow.card' }, ...files.map((content, i) => instance(pick(f.file, { State: i ? 'default' : 'hover' }), { w: 'fill', edit: { file: { content } } })))

function situation(lib, d, f, { title, note, user, documents, files, listAt, ...rest }) {
  return board(
    title,
    { w: PAGE.w, h: 'auto', layout: 'column', gap: 'space.14' },
    board('what', { w: 'fill', h: 'auto', layout: 'column', gap: 'space.4' }, text('title', title, { style: 'panel-title', color: 'color.text', w: 'fill' }), text('note', note, { style: 'control', color: 'color.muted', w: 'fill' })),
    board(
      'Page',
      { w: PAGE.w, h: PAGE.h, clip: true, radius: 'radius.row', fill: 'color.surface', stroke: outline('color.line') },
      frontPage(lib, f, { user, documents }),
      rect('backdrop', { x: 0, y: 0, w: PAGE.w, h: PAGE.h, fill: 'color.ink', opacity: 0.38 }),
      dialog(lib, d, f, rest),
      files ? fileList(f, files, listAt) : null,
    ),
  )
}

/** The board the owner agreed on 2026-12-24: four situations. */
export function conflictBoard(lib, d, f) {
  const ana = { user: 'Ana', documents: [['Thesis', '5 min ago'], ['Letter to Ben', '2 h ago'], ['Seminar paper', '12/22/2026']], all: 2, value: 'Thesis.claudia · in use, changed 5 min ago', at: 160 }
  const ben = { user: 'Ben', documents: [['Thesis', '2 h ago'], ['Shopping list', '3 h ago']], all: 10, chosen: 'one file', value: 'Choose a file…', waits: true, at: 60 }
  const row = (name, ...kids) => board(name, { w: 'fill', h: 'auto', layout: 'row', gap: 'space.40' }, ...kids)
  const show = (o) => situation(lib, d, f, o)
  return board(
    'Several files of one document',
    { w: 2 * PAGE.w + 3 * 40, h: 'auto', layout: 'column', gap: 'space.40', pad: 'space.40', fill: 'color.page' },
    board(
      'head',
      { w: 'fill', h: 'auto', layout: 'column', gap: 'space.8' },
      text('title', 'Several files of one document: claudia asks when it is opened', { style: 'dialog-title', color: 'color.text', w: 'fill' }),
      text('note', 'E18.13, task 1212. The front page stays as it is and lists “Thesis” once. The other files are moved only once the document has opened.', { style: 'body', color: 'color.muted', w: 'fill' }),
    ),
    row(
      'Ana',
      show({ ...ana, title: '1  Ana presses Open: two files, once merging is built', note: 'Merging comes first and is chosen beforehand. One press on Open, and she is in her document.', chosen: 'merge' }),
      show({ ...ana, title: '2  The same, until merging is built', note: 'The file in use is chosen beforehand, so that Open works at once. Merge says “This is not in this build yet.”', chosen: 'one file' }),
    ),
    row(
      'Ben',
      show({ ...ben, title: '3  Ben presses Open: ten files, and claudia has used none', note: 'Same dialog. The list starts with the file changed last. Open waits until Ben has chosen.', files: TEN, listAt: 358 }),
      show({ ...ben, title: '4  Later, with encryption (M9): Ben can open 5 of the 10 files', note: 'claudia has tried his name and password on all ten. Only the five that open are offered; the others are left alone.', open: 5, files: [0, 1, 3, 4, 7].map((i) => TEN[i]), listAt: 378 }),
    ),
  )
}
