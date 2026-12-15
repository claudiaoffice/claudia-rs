// The font designs of claudia (E3.13, E3.3) for penpot/claudia-fonts.penpot: the screens that were built, made of the
// tokens and of components like the rest of the generator (FontsDialog.vue, FontNotice.vue, ReplaceFontDialog.vue,
// AddFontDialog.vue, MoveFontDialog.vue, AdminSignIn.vue, AdminShell.vue + AdminFonts.vue, AddFontsDialog.vue), the
// status of every design, and the overview of what is where.
//
// The words are the product's own (web/app/lib/fonts-in-document.ts, add-font.ts, admin-fonts.ts, English catalogue);
// the example is the one of the mock-ups and of the E2E world: a composes document "report", imported from
// report.docx, on "Studio server".
import { board, circle, component, instance, parseColorText, pick, rect, text, variantSet } from './model.mjs'
import { vector } from './library.mjs'

// --- text styles the font screens need, beyond those of the main file ------------------------------------------
// They are added to TYPE only by build-fonts.mjs (extendScale), so the main file's build does not change.
export const FONT_TYPE = {
  'table-head': { font: 'ui', size: 11, weight: 'bold', lh: 'normal', ls: 0.06, transform: 'uppercase', note: 'the head of the Fonts… table (FontsDialog.vue thead th)' },
  'font-cell': { font: 'ui', size: 13, weight: 'regular', lh: 1.45, note: 'a cell of the Fonts… table, a notice (FontsDialog.vue .fonts, FontNotice.vue)' },
  'font-status': { font: 'ui', size: 13, weight: 'semibold', lh: 1.45, note: 'the status of a font in words (FontsDialog.vue .status)' },
  'font-family': { font: 'ui', size: 15, weight: 'regular', lh: 1.45, note: 'a family name in Fonts… and Replace… (.family, .name)' },
  'font-strong': { font: 'ui', size: 14, weight: 'semibold', lh: 1.45, note: 'a group name in a dialog (AddFontDialog.vue legend, .choice-name)' },
  'font-file': { font: 'mono', size: 13, weight: 'regular', lh: 'normal', note: 'a font file name (AddFontsDialog.vue .file)' },
  'settings-bar': { font: 'ui', size: 14, weight: 'medium', lh: 'normal', note: 'the title bar of Server settings (AdminShell.vue .bar)' },
  'settings-title': { font: 'display', size: 23, weight: 'medium', lh: 1.3, note: 'the title of a settings page (AdminFonts.vue h1)' },
  'settings-heading': { font: 'display', size: 17, weight: 'medium', lh: 'normal', note: 'a heading of a settings page (AdminFonts.vue h2)' },
  'settings-lead': { font: 'ui', size: 13.5, weight: 'regular', lh: 1.45, note: 'the line under a settings title (.lead, .summary)' },
  'settings-family': { font: 'ui', size: 17, weight: 'regular', lh: 'normal', note: 'a family in Server settings ▸ Fonts (.family)' },
  'settings-head': { font: 'ui', size: 11, weight: 'semibold', lh: 'normal', ls: 0.04, transform: 'uppercase', note: 'the head of the families table (AdminFonts.vue thead th)' },
  'card-title': { font: 'ui', size: 14.5, weight: 'semibold', lh: 'normal', note: 'the name of a collection (AdminFonts.vue h3)' },
  'may-go': { font: 'ui', size: 12, weight: 'medium', lh: 'normal', note: 'who may receive a font (MayGoBadge.vue)' },
  'side-item': { font: 'ui', size: 14, weight: 'regular', lh: 'normal', note: 'a page in the settings sidebar (AdminShell.vue .side button)' },
  'side-server': { font: 'ui', size: 13.5, weight: 'semibold', lh: 'normal', note: 'the server in the settings sidebar (.server-label)' },
  'design-title': { font: 'display', size: 34, weight: 'medium', lh: 1.2, note: 'the title of a page of this design file' },
  'design-heading': { font: 'display', size: 20, weight: 'medium', lh: 1.3, note: 'the title of a design on a page of this design file' },
  'design-text': { font: 'ui', size: 14, weight: 'regular', lh: 1.5, note: 'what a design is, on a page of this design file' },
}

// --- colours the stylesheets mix (color-mix in srgb), in the light scheme -------------------------------------
const rgb = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16))
const toHex = (c) => `#${c.map((v) => Math.round(v).toString(16).padStart(2, '0')).join('').toUpperCase()}`
/** color-mix(in srgb, a p%, b) with b a colour token or 'transparent': { raw, opacity } (premultiplied, as CSS mixes). */
export function mix(tokens, a, p, b) {
  const A = parseColorText(tokens.value(a))
  const B = b === 'transparent' ? { hex: '#000000', opacity: 0 } : parseColorText(tokens.value(b))
  const pa = p / 100
  const alpha = A.opacity * pa + B.opacity * (1 - pa)
  const ca = rgb(A.hex)
  const cb = rgb(B.hex)
  const c = ca.map((v, i) => (alpha === 0 ? 0 : (v * A.opacity * pa + cb[i] * B.opacity * (1 - pa)) / alpha))
  return { raw: toHex(c), opacity: Math.round(alpha * 1000) / 1000 }
}

// --- the example ----------------------------------------------------------------------------------------------
const SERVER = 'Studio server'
const ROWS = [
  { family: 'Fraunces', status: 'as-written', used: 'Title, Heading 1, + 1', shown: 'the same file, from the server' },
  { family: 'Inter', status: 'as-written', used: 'Body text, List, + 4', shown: 'the same file, from the server', open: true },
  { family: 'Source Serif 4', status: 'kept', used: 'Quote', shown: 'the file kept in this document', note: 'this server does not have it' },
  { family: 'Liberation Serif', status: 'other-version', used: 'Endnote', shown: 'another file here than the one it was written with' },
  { family: 'Calibri', status: 'stand-in', used: 'Table text, Caption', shown: 'Carlito: same widths, same breaks' },
  { family: 'Segoe UI', status: 'missing', used: 'Footer', shown: 'Inter: widths differ' },
]
const INTER_USES = [
  ['Body text', 'sets Inter'],
  ['List', 'based on Body text'],
  ['List Bullet', 'based on List'],
  ['Header', 'sets Inter'],
  ['Footnote', 'based on Body text'],
  ['Table heading', 'based on Header'],
]
const STATUS = {
  'as-written': { sign: '✓', words: 'As written', actions: [] },
  kept: { sign: '✓', words: 'Kept', actions: ['Add to server…'] },
  'other-version': { sign: '≠', words: 'Other version', actions: ['Use this version'] },
  'stand-in': { sign: '≈', words: 'Stand-in', actions: ['Add font…'] },
  missing: { sign: '✗', words: 'Missing', actions: ['Replace…', 'Add font…'] },
}
const SENTENCE = '3 of 6 fonts are not as written: Footer (Segoe UI, missing) and Endnote (Liberation Serif, another version) may break differently; Calibri is drawn in Carlito, which has the same widths, so the lines break the same.'
const NOTICE = 'This document may break differently: Segoe UI is missing and Liberation Serif is another version.'

// --- the parts ------------------------------------------------------------------------------------------------

/** The components of the font screens. `lib`: the front page's library (Button); `d`: the dialogs' (header, check box, input). */
export function buildFontsLibrary(lib, d, tokens) {
  const f = {}
  const ok = mix(tokens, 'color.teal', 72, 'color.text')
  const bad = mix(tokens, 'color.rose', 72, 'color.text')
  const own = mix(tokens, 'color.iris', 80, 'color.text')

  // Fonts / Status: the sign and the word, never colour alone (FontsDialog.vue .status, BITV)
  f.status = variantSet('Status', 'Fonts', { Status: Object.keys(STATUS) }, ({ Status }) => board('Status', { layout: 'row', align: 'center' }, text('label', `${STATUS[Status].sign} ${STATUS[Status].words}`, { style: 'font-status', color: 'color.text' })), { w: 900 })

  // Fonts / May go: who may receive a font (MayGoBadge.vue; D1041)
  f.mayGo = variantSet(
    'May go',
    'Fonts',
    { Who: ['anywhere', 'this-server'] },
    ({ Who }) => {
      const anywhere = Who === 'anywhere'
      const ink = anywhere ? ok : own
      const icon = anywhere
        ? vector('tick', 'M2 6.5l2.6 2.5L10 3.5', 11 / 12, { stroke: { raw: ink.raw, width: 1.6, align: 'center', cap: 'round' } })
        : board('half', { w: 12, h: 12 }, circle('ring', { x: 1.2, y: 1.2, w: 9.6, h: 9.6, stroke: { raw: ink.raw, width: 1.5, align: 'center' } }), vector('half', 'M6 1.2a4.8 4.8 0 010 9.6z', 1, { fill: { raw: ink.raw } }))
      return board('May go', { layout: 'row', align: 'center', gap: 5, pad: ['space.2', 'space.9'], radius: 'radius.pill', fill: mix(tokens, anywhere ? 'color.teal' : 'color.iris', 14, 'transparent') }, icon, text('label', anywhere ? 'Anywhere' : 'This server', { style: 'may-go', color: ink }))
    },
    { w: 400 },
  )

  // Fonts / Verdict: what Add fonts… will do with a file (AddFontsDialog.vue .verdict)
  f.verdict = variantSet(
    'Verdict',
    'Fonts',
    { Verdict: ['ok', 'bad'] },
    ({ Verdict }) => {
      const good = Verdict === 'ok'
      return board('Verdict', { layout: 'row', align: 'center', pad: ['space.2', 'space.9'], radius: 'radius.pill', fill: mix(tokens, good ? 'color.teal' : 'color.rose', 14, 'transparent') }, text('label', good ? 'Will be added' : 'Left out', { style: 'may-go', color: good ? ok : bad }))
    },
    { w: 400 },
  )

  // Fonts / Radio: a choice of one (the native radio button, as the dialogs draw it)
  f.radio = variantSet(
    'Radio',
    'Fonts',
    { Checked: ['no', 'yes'] },
    ({ Checked }) => {
      const on = Checked === 'yes'
      return board('Radio', { w: 'size.check', h: 'size.check' }, circle('ring', { w: 'size.check', h: 'size.check', fill: on ? 'color.app' : 'color.surface', stroke: { color: on ? 'color.app' : 'color.line-field', width: 'border.1' } }), ...(on ? [circle('dot', { x: 5, y: 5, w: 6, h: 6, fill: { raw: '#FFFFFF' } })] : []))
    },
    { w: 400 },
  )

  // Fonts / Font notice: the notice on opening (FontNotice.vue; D1051, which replaces the banner of D1306)
  const btn = (Kind, label) => instance(pick(lib.button, { Kind, Size: 'regular', State: 'default' }), { nested: true, edit: { label: { content: label } } })
  f.notice = component(
    board(
      'Font notice',
      { w: 1100, h: 'auto', layout: 'row', align: 'center', gap: 'space.12', pad: ['space.6', 'space.12'], fill: mix(tokens, 'color.apricot', 28, 'color.surface') },
      text('sign', '△', { style: 'font-cell', color: 'color.ink' }),
      text('said', NOTICE, { style: 'font-cell', color: 'color.ink', w: 'fill' }),
      btn('default', 'Dismiss'),
      btn('primary', 'Fonts…'),
    ),
    { name: 'Font notice', path: 'Fonts' },
  )

  f.colors = { ok, bad, own }
  return f
}

// --- the screens ----------------------------------------------------------------------------------------------

const button = (lib, label, Kind = 'default', o = {}) => instance(pick(lib.button, { Kind, Size: 'regular', State: o.disabled ? 'disabled' : 'default' }), { edit: { label: { content: label } } })
const header = (d, title) => instance(d.dialogHeader, { edit: { title: { content: title } } })
const shell = (name, width, ...children) =>
  board(name, { w: width, h: 'auto', layout: 'column', gap: 'space.14', pad: ['space.24', 'space.26'], radius: 'radius.dialog', fill: 'color.surface', stroke: { color: 'color.line-field', width: 'border.1' }, shadow: 'shadow.card' }, ...children)
const muted = (name, t, o = {}) => text(name, t, { style: 'hint', color: 'color.muted', w: 'fill', ...o })
const divider = () => rect('line', { w: 'fill', h: 'border.1', fill: 'color.line' })
const buttons = (...kids) => board('buttons', { w: 'fill', layout: 'row', align: 'center', justify: 'end', gap: 'space.8' }, ...kids)

/** The height of Server settings below its title bar (the page is as tall as the window; AdminShell.vue). */
const BODY_H = 880

const COLS = { status: 118, family: 116, used: 140, actions: 232 }
function cell(name, w, ...kids) {
  return board(name, { w, h: 'auto', layout: 'column', gap: 0, pad: 'space.8' }, ...kids)
}

/** Format ▸ Style ▸ Fonts… (FontsDialog.vue). `editor`: the buttons of editors and owners; a viewer gets none. */
export function fontsDialog(lib, d, f, { editor = true } = {}) {
  const head = board(
    'head',
    { w: 'fill', layout: 'column', gap: 0 },
    board('cells', { w: 'fill', layout: 'row', align: 'center' }, ...[['Status', COLS.status], ['Family', COLS.family], ['Used by', COLS.used], ['Laid out with', 'fill']].map(([t, w]) => board(t, { w, layout: 'row', pad: ['space.4', 'space.8'] }, text('label', t, { style: 'table-head', color: 'color.muted' }))), editor ? board('Actions', { w: COLS.actions, h: 1 }) : null),
    divider(),
  )
  const rows = ROWS.map((r) => {
    const s = STATUS[r.status]
    const line = board(
      'cells',
      { w: 'fill', layout: 'row', align: 'center' },
      cell('Status', COLS.status, instance(pick(f.status, { Status: r.status }), {})),
      cell('Family', COLS.family, text('family', r.family, { style: 'font-family', color: 'color.text', w: 'fill' })),
      cell('Used by', COLS.used, board('used', { w: 'fill', layout: 'row', gap: 'space.4', align: 'center' }, r.open ? null : text('styles', r.used, { style: 'font-cell', color: 'color.text', w: 'fill' }), text('fold', r.open ? '▴' : '▾', { style: 'link', color: 'color.app-text' }))),
      cell('Laid out with', 'fill', text('shown', r.shown, { style: 'font-cell', color: 'color.muted', w: 'fill' }), r.note ? text('kept note', r.note, { style: 'hint', color: 'color.muted', w: 'fill' }) : null),
      editor ? board('Actions', { w: COLS.actions, layout: 'row', gap: 'space.8', justify: 'end', pad: 'space.8' }, ...s.actions.map((a) => button(lib, a))) : null,
    )
    const uses = r.open
      ? board(
          'Used by, in full',
          { w: 'fill', layout: 'column', gap: 'space.4', pad: 'space.8' },
          ...INTER_USES.map(([name, how]) => board(name, { layout: 'row', gap: 'space.10', align: 'center' }, text('style', name, { style: 'link-strong', color: 'color.app-text' }), text('how', how, { style: 'hint', color: 'color.muted' }))),
          text('note', editor ? '6 styles. Replace… would change Body text, Header; the rest follow.' : '6 styles.', { style: 'hint', color: 'color.muted', w: 'fill', m: ['space.2', 0, 0, 0] }),
        )
      : null
    return board(`row ${r.family}`, { w: 'fill', layout: 'column', gap: 0 }, line, divider(), uses, uses ? divider() : null)
  })
  const keep = editor
    ? board(
        'Keep',
        { w: 'fill', layout: 'column', gap: 'space.6' },
        board('label', { layout: 'row', align: 'center', gap: 'space.8' }, instance(pick(d.checkbox, { Checked: 'no' }), {}), text('label', 'Also keep the fonts this server has', { style: 'font-cell', color: 'color.text' }), text('cost', '(+3 MB)', { style: 'font-cell', color: 'color.muted' })),
        muted('note', 'Fonts this server lacks are always kept: Source Serif 4 (0.6 MB, sealed with the document). Tick this so the document looks the same on any server. A font that may only stay on this server is never kept.'),
      )
    : null
  return shell(
    editor ? 'Fonts in this document (editor or owner)' : 'Fonts in this document (viewer)',
    820,
    header(d, 'Fonts in this document'),
    muted('under title', `report · imported from report.docx · laid out with the fonts of ${SERVER}`),
    text('sentence', SENTENCE, { style: 'body', color: 'color.text', w: 'fill' }),
    board('Fonts', { w: 'fill', layout: 'column', gap: 0 }, head, ...rows),
    keep,
    buttons(editor ? text('Fonts on server', `Fonts on ${SERVER}…`, { style: 'control', color: 'color.app-text', w: 'fill' }) : null, button(lib, 'Close')),
  )
}

/** The notice on opening, under the menu bar (FontNotice.vue). */
export const fontNotice = (f) => instance(f.notice, {})

/** Replace Segoe UI with… (ReplaceFontDialog.vue; D1052). */
export function replaceDialog(lib, d, f) {
  const choice = (family, how, on = false) => board(family, { w: 'fill', layout: 'row', align: 'center', gap: 'space.10', pad: ['space.5', 'space.4'], radius: 'radius.chip' }, instance(pick(f.radio, { Checked: on ? 'yes' : 'no' }), {}), text('name', family, { style: 'font-family', color: 'color.text', w: 'fill' }), text('how', how, { style: 'hint', color: 'color.muted' }))
  const group = (title, ...kids) => board(title, { w: 'fill', layout: 'column', gap: 0, m: ['space.10', 0, 0, 0] }, text('legend', title, { style: 'label', color: 'color.muted' }), ...kids)
  return shell(
    'Replace Segoe UI with…',
    440,
    header(d, 'Replace Segoe UI with…'),
    instance(pick(d.input, { State: 'focus' }), { w: 'fill', edit: { value: { content: 'Search, or type a name that is not here' } } }),
    group(`On ${SERVER}`, choice('Arimo', 'other widths'), choice('Carlito', 'other widths'), choice('Inter', 'other widths', true), choice('Selawik', 'same widths')),
    group('In this document', choice('Source Serif 4', 'kept · other widths')),
    muted('note', 'Changes 1 style (Footer). One step in the history; undo brings Segoe UI back.'),
    buttons(button(lib, 'Cancel'), button(lib, 'Replace', 'primary')),
  )
}

/** The administrator's sign-in inside a dialog (AdminSignIn.vue; D153, D1057). */
function signIn(lib) {
  const fld = (label, value) => instance(pick(lib.field, { Value: 'filled', Trailing: 'none' }), { w: 220, edit: { label: { content: label }, value: { content: value } } })
  return board('Sign-in', { w: 'fill', layout: 'column', gap: 'space.6' }, board('fields', { layout: 'row', gap: 'space.12' }, fld('Administrator name', 'anna'), fld('Password', '••••••••')), muted('note', `This tab is not signed in to ${SERVER}’s settings.`))
}

/** Add a font for Segoe UI (AddFontDialog.vue; D1056, D1057): the files checked, then where it should go. */
export function addFontDialog(lib, d, f) {
  const line = (file, verdict, description, o = {}) =>
    board(
      file,
      { w: 'fill', layout: 'column', gap: 'space.4', pad: ['space.8', 'space.12'], radius: 'radius.field', stroke: { color: 'color.line', width: 'border.1' } },
      board('head', { w: 'fill', layout: 'row', justify: 'space-between', gap: 'space.12' }, text('file', file, { style: 'button-panel', color: 'color.text' }), text('verdict', verdict, { style: 'button-panel', color: o.bad ? f.colors.bad : f.colors.ok })),
      muted('description', description),
      o.why ? text('why', o.why, { style: 'hint', color: f.colors.bad, w: 'fill' }) : null,
      o.note ? muted('note', o.note) : null,
    )
  const choice = (on, name, subs, extra) =>
    board(name, { w: 'fill', layout: 'column', gap: 'space.6' }, board('choice', { w: 'fill', layout: 'row', gap: 'space.10' }, instance(pick(f.radio, { Checked: on ? 'yes' : 'no' }), {}), board('words', { w: 'fill', layout: 'column', gap: 'space.2' }, text('name', name, { style: 'font-strong', color: 'color.text', w: 'fill' }), ...subs.map((s) => muted('sub', s)))), extra)
  return shell(
    'Add a font for Segoe UI',
    720,
    header(d, 'Add a font for Segoe UI'),
    board('pick', { w: 'fill', layout: 'row', align: 'center', gap: 'space.12' }, button(lib, 'Add more files…'), muted('hint', 'TrueType or OpenType files of Segoe UI. Nothing changes before you press Add font.')),
    board('The files, checked', { w: 'fill', layout: 'column', gap: 'space.6' },
      line('SegoeUI-Regular.ttf', '✓ may be kept', 'Segoe UI · Regular · TrueType · 0.9 MB'),
      line('SegoeUI-Bold.ttf', '✓ may be kept', 'Segoe UI · Bold · TrueType · 0.9 MB'),
      line('SegoeUI-Black.otf', '✓ may be kept', 'Segoe UI · Black · OpenType (CFF) · 0.4 MB', { note: 'Shown on screen; printed in a stand-in until Claudia can print this kind of font' }),
      line('SegoeUI-Light.ttf', '✗ may only be shown and printed', 'Segoe UI · Light · TrueType · 0.9 MB', { bad: true, why: 'Its licence allows preview and print only, so neither this document nor the server can use it. Segoe UI stays as it is.' }),
    ),
    muted('not chosen', 'Italic and Bold Italic not chosen.'),
    board('Where should it go?', { w: 'fill', layout: 'column', gap: 'space.10' },
      text('legend', 'Where should it go?', { style: 'font-strong', color: 'color.text' }),
      choice(true, `Add to ${SERVER}`, ['Every document on this server can use it. Only this server’s people receive it; its file never leaves with a download or an export, and a PDF carries only the letters it uses. Needs the server administrator’s sign-in.'], board('indent', { w: 'fill', layout: 'row', pad: [0, 0, 0, 26] }, signIn(lib))),
      choice(false, 'Only to this document', ['kept inside it (2.2 MB); it goes along when the document is downloaded']),
    ),
    buttons(button(lib, 'Cancel'), button(lib, 'Add font', 'primary')),
  )
}

/** Add Source Serif 4 to Studio server? (MoveFontDialog.vue; D1058, D1059) */
export function moveDialog(lib, d) {
  return shell(
    'Add Source Serif 4 to Studio server?',
    640,
    header(d, `Add Source Serif 4 to ${SERVER}?`),
    text('said', `Everyone using ${SERVER} will find it under Server settings ▸ Fonts. Only this server’s people receive it; its file never leaves with a download or an export, and a PDF carries only the letters it uses. This document stops keeping it.`, { style: 'body', color: 'color.text', w: 'fill' }),
    instance(pick(lib.field, { Value: 'filled', Trailing: 'none' }), { w: 'fill', edit: { label: { content: 'Licence, in words (the administrator can change it later)' }, value: { content: 'Embedded in report.docx; licence not stated' } } }),
    signIn(lib),
    buttons(button(lib, 'Cancel'), button(lib, 'Add to server', 'primary')),
  )
}

/** Server settings ▸ Fonts (AdminShell.vue + AdminFonts.vue; slice f, D1041): the page as it was built. */
export function serverSettingsFonts(lib, d, f, tokens) {
  const paper = (p) => mix(tokens, 'color.paper', p, 'transparent')
  const sideItem = (label, on = false) => board(label, { w: 'fill', layout: 'row', align: 'center', gap: 'space.10', pad: ['space.8', 'space.10'], radius: 'radius.field', fill: on ? paper(12) : undefined }, text('label', label, { style: on ? 'settings-bar' : 'side-item', color: on ? 'color.paper' : paper(80) }))
  const side = board(
    'Sidebar',
    { w: 220, h: 'fill', layout: 'column', gap: 'space.2', pad: ['space.16', 'space.12'], fill: 'color.ink' },
    board('server', { w: 'fill', layout: 'column', gap: 0, pad: ['space.2', 'space.6', 'space.14', 'space.6'] }, text('label', 'anna’s server', { style: 'side-server', color: 'color.paper' }), text('host', '127.0.0.1:8766', { style: 'mono-value', color: paper(55) }), text('you', 'Signed in as anna', { style: 'count', color: paper(38), m: ['space.3', 0, 0, 0] })),
    rect('line', { w: 'fill', h: 'border.1', fill: paper(15), m: ['space.2', 0, 'space.12', 0] }),
    sideItem('AI model'),
    sideItem('Typesetting'),
    sideItem('Fonts', true),
    sideItem('Access & documents'),
    board('spacer', { w: 'fill', h: 'fill' }),
    text('Sign out', 'Sign out', { style: 'control', color: paper(55), m: ['space.8', 'space.10'] }),
  )
  const card = (name, sub, who, meta) =>
    board(name, { w: 268, h: 'auto', layout: 'column', gap: 0, pad: ['space.14', 'space.16'], radius: 12, fill: 'color.surface', stroke: { color: 'color.line-field', width: 'border.1' } }, text('name', name, { style: 'card-title', color: 'color.text' }), text('sub', sub, { style: 'summary', color: 'color.muted', w: 'fill', m: ['space.3', 0, 'space.8', 0] }), instance(pick(f.mayGo, { Who: who }), {}), text('meta', meta, { style: 'summary', color: 'color.muted', w: 'fill', m: ['space.8', 0, 0, 0] }))
  const bad = mix(tokens, 'color.rose', 72, 'color.text')
  const head = board('head', { w: 'fill', layout: 'row', align: 'center', fill: mix(tokens, 'color.line', 60, 'transparent') }, ...[['Family', 204], ['Font styles', 142], ['Collection', 208], ['May go', 168], ['Stands in for', 'fill']].map(([t, w]) => board(t, { w, layout: 'row', pad: ['space.9', 'space.12'] }, text('label', t, { style: 'settings-head', color: 'color.muted' }))))
  const fam = (family, styles, collection, who, standsIn, problem) => {
    const troubled = problem ? mix(tokens, 'color.rose', 5, 'transparent') : undefined
    return board(
      family,
      { w: 'fill', layout: 'column', gap: 0, fill: troubled },
      board('cells', { w: 'fill', layout: 'row', align: 'center' }, ...[[text('family', family, { style: 'settings-family', color: 'color.text' }), 204], [text('styles', styles, { style: 'control', color: 'color.muted' }), 142], [text('collection', collection, { style: 'control', color: 'color.text' }), 208], [instance(pick(f.mayGo, { Who: who }), {}), 168], [text('stands in', standsIn, { style: 'control', color: 'color.text', w: 'fill' }), 'fill']].map(([k, w], i) => board(['Family', 'Font styles', 'Collection', 'May go', 'Stands in for'][i], { w, layout: 'row', pad: ['space.10', 'space.12'] }, k))),
      problem ? board('problem', { w: 'fill', layout: 'row', pad: [0, 'space.12', 'space.10', 'space.12'] }, text('problem', `⚠ ${problem}`, { style: 'summary', color: bad, w: 'fill' })) : null,
      divider(),
    )
  }
  const main = board(
    'Fonts page',
    { w: 'fill', h: 'fill', layout: 'column', gap: 0, pad: ['space.28', 'space.36'], fill: 'color.page' },
    board('head', { w: 'fill', layout: 'row', align: 'center', justify: 'space-between', gap: 'space.16' }, text('title', 'Fonts', { style: 'settings-title', color: 'color.text' }), button(lib, 'Add fonts…', 'primary')),
    text('lead', 'The fonts every document on this server is laid out, shown and printed with.', { style: 'settings-lead', color: 'color.muted', w: 'fill', m: ['space.4', 0, 'space.14', 0] }),
    board('summary', { w: 'fill', layout: 'row', align: 'center', gap: 'space.12' }, text('said', '10 families · 28 files · 2 collections', { style: 'settings-lead', color: 'color.text' }), board('pill', { layout: 'row', pad: ['space.3', 'space.10'], radius: 'radius.pill', fill: mix(tokens, 'color.rose', 14, 'transparent') }, text('label', '2 files not usable', { style: 'summary', color: bad }))),
    text('Collections', 'Collections', { style: 'settings-heading', color: 'color.text', m: [22, 0, 'space.10', 0] }),
    board('cards', { w: 'fill', layout: 'row', gap: 'space.12' }, card('Shipped with Claudia', '9 families · OFL-1.1', 'anywhere', 'Always here. A font of the same family and style in another collection is used instead.'), card('City office fonts', '1 family · Licensed to the City', 'this-server', 'Set up by whoever runs the server; changed on its disk only. 2 files not used.')),
    board('families head', { w: 'fill', layout: 'row', align: 'center', justify: 'space-between', m: [22, 0, 'space.10', 0] }, text('Families', 'Families', { style: 'settings-heading', color: 'color.text' }), board('filters', { layout: 'row', gap: 'space.6' }, board('All 10', { layout: 'row', pad: ['space.4', 'space.11'], radius: 'radius.pill', fill: 'color.ink' }, text('label', 'All 10', { style: 'summary', color: 'color.paper' })), board('Stand-ins 6', { layout: 'row', pad: ['space.4', 'space.11'] }, text('label', 'Stand-ins 6', { style: 'summary', color: 'color.text' })), board('Not usable 2', { layout: 'row', pad: ['space.4', 'space.11'], radius: 'radius.pill', fill: mix(tokens, 'color.rose', 14, 'transparent') }, text('label', 'Not usable 2', { style: 'summary', color: bad })))),
    board('Search families', { w: 'fill', layout: 'row', pad: ['space.9', 'space.12'], radius: 'radius.control', fill: 'color.surface', stroke: { color: 'color.line-field', width: 'border.1' }, m: ['space.4', 0, 'space.12', 0] }, text('placeholder', 'Search families…', { style: 'control', color: 'color.muted' })),
    head,
    fam('Arimo', 'variable · 2', 'Shipped with Claudia', 'anywhere', 'Arial, Helvetica, Liberation Sans'),
    fam('Caladea', '4', 'Shipped with Claudia', 'anywhere', 'Cambria'),
    fam('Carlito', '4', 'Shipped with Claudia', 'anywhere', 'Calibri'),
    fam('Cousine', '4', 'Shipped with Claudia', 'anywhere', 'Courier New, Courier, Liberation Mono'),
    fam('Rathaus Serif', '2 of 3', 'City office fonts', 'this-server', '—', 'Bold Italic is not used: the file forbids embedding (fsType 2), so no PDF could carry it.'),
    fam('Tinos', '4', 'Shipped with Claudia', 'anywhere', 'Times New Roman, Times, Liberation Serif'),
    text('hint', 'A stand-in is used when a document asks for a family this server lacks. Arimo, Caladea, Carlito, Cousine, Gelasio, Tinos have the same widths as the fonts they stand in for, so lines and pages break as in the original.', { style: 'summary', color: 'color.muted', w: 'fill', m: ['space.12', 0, 0, 0] }),
  )
  return board(
    'Server settings ▸ Fonts',
    { w: 1400, h: 'auto', layout: 'column', gap: 0, fill: 'color.page', clip: true },
    board('Title bar', { w: 'fill', h: 46, layout: 'row', align: 'center', justify: 'center', fill: 'color.ink' }, text('title', 'Server settings', { style: 'settings-bar', color: 'color.paper' })),
    board('body', { w: 'fill', h: BODY_H, layout: 'row', gap: 0 }, side, main),
  )
}

/** Add fonts to anna's server, the check step (AddFontsDialog.vue; slice f, D1041, D94). */
export function addFontsDialog(lib, d, f, tokens) {
  const bad = mix(tokens, 'color.rose', 72, 'color.text')
  const line = (file, desc, good, note) =>
    board(file, { w: 'fill', layout: 'column', gap: 'space.3', pad: ['space.10', 'space.14'], radius: 'radius.row', stroke: { color: 'color.line-field', width: 'border.1' }, fill: good ? undefined : mix(tokens, 'color.rose', 5, 'transparent') }, board('head', { w: 'fill', layout: 'row', justify: 'space-between', gap: 'space.10' }, text('file', file, { style: 'font-file', color: 'color.text' }), instance(pick(f.verdict, { Verdict: good ? 'ok' : 'bad' }), {})), text('description', desc, { style: 'summary', color: 'color.muted' }), note ? text('note', note, { style: 'summary', color: bad, w: 'fill' }) : null)
  return shell(
    'Add fonts to anna’s server (check)',
    640,
    header(d, 'Add fonts to anna’s server'),
    board('collection', { w: 'fill', layout: 'row', align: 'center', gap: 'space.10' }, text('name', 'City house fonts', { style: 'h3', color: 'color.text' }), instance(pick(f.mayGo, { Who: 'this-server' }), {})),
    board('checks', { w: 'fill', layout: 'column', gap: 'space.8' }, line('HausschriftSans-Bold.ttf', 'Hausschrift Sans · Bold · TrueType', true), line('HausschriftSans-BoldItalic.ttf', 'Hausschrift Sans · Bold Italic · TrueType', false, 'The file forbids embedding (fsType 2), so no PDF could carry it.'), line('HausschriftSans-Italic.ttf', 'Hausschrift Sans · Italic · TrueType', true), line('HausschriftSans-Regular.ttf', 'Hausschrift Sans · Regular · TrueType', true)),
    board('scope', { w: 'fill', layout: 'column', gap: 'space.6', pad: ['space.12', 'space.16'], radius: 'radius.row', fill: mix(tokens, 'color.apricot', 10, 'transparent') }, ...['Adds 3 fonts in 1 family to anna’s server. From now on every document here that asks for Hausschrift Sans is laid out, shown and printed with them.', 'Only people using this server receive them.', 'This server has no access secret, so everyone who can reach it counts as its people.'].map((t) => text('said', t, { style: 'control', color: 'color.text', w: 'fill' }))),
    buttons(button(lib, 'Back'), button(lib, 'Add 3 fonts', 'primary')),
  )
}

// --- what each design is --------------------------------------------------------------------------------------

export const STATUSES = {
  built: { label: 'Agreed & built', fill: ['color.teal', 14], ink: ['color.teal', 72] },
  agreed: { label: 'Agreed, not built yet', fill: ['color.apricot', 22], ink: ['color.apricot', 60] },
  superseded: { label: 'Superseded', fill: ['color.rose', 14], ink: ['color.rose', 72] },
  exploration: { label: 'Earlier exploration', fill: ['color.iris', 12], ink: ['color.iris', 80] },
  screenshot: { label: 'As built (screenshot)', fill: ['color.teal', 14], ink: ['color.teal', 72] },
  architecture: { label: 'Architecture as built', fill: ['color.teal', 14], ink: ['color.teal', 72] },
  'architecture-superseded': { label: 'Architecture, font part superseded', fill: ['color.rose', 14], ink: ['color.rose', 72] },
}

/** Fonts / Design status: the label every design on these pages carries. */
export function buildStatusLabel(tokens) {
  return variantSet(
    'Design status',
    'Fonts',
    { Status: Object.keys(STATUSES) },
    ({ Status }) => {
      const s = STATUSES[Status]
      return board('Design status', { layout: 'row', align: 'center', pad: ['space.4', 'space.12'], radius: 'radius.pill', fill: mix(tokens, s.fill[0], s.fill[1], 'transparent') }, text('label', s.label, { style: 'font-status', color: mix(tokens, s.ink[0], s.ink[1], 'color.text') }))
    },
    { w: 1300 },
  )
}

/** A design with what it is above it: title, status, decisions, where it comes from, and a note. */
export function labelled(statusSet, item, design) {
  const width = Math.max(900, typeof design.w === 'number' ? design.w : 900)
  return board(
    item.title,
    { w: width, h: 'auto', layout: 'column', gap: 'space.12' },
    board('label', { w: 'fill', layout: 'column', gap: 'space.6' },
      board('title', { w: 'fill', layout: 'row', align: 'center', gap: 'space.12' }, text('name', item.title, { style: 'design-heading', color: 'color.text' }), instance(pick(statusSet, { Status: item.status }), {})),
      text('decisions', `Decisions: ${item.decisions}`, { style: 'design-text', color: 'color.text', w: 'fill' }),
      text('source', `From ${item.source}`, { style: 'mono-value', color: 'color.muted', w: 'fill' }),
      item.note ? text('note', item.note, { style: 'design-text', color: 'color.muted', w: 'fill' }) : null,
    ),
    design,
  )
}

/** The first page: what is where, and in which state. */
export function overview(statusSet, items, pages) {
  const col = (t, w) => board(t, { w, layout: 'row', pad: ['space.8', 'space.10'] }, text('label', t, { style: 'table-head', color: 'color.muted' }))
  const rows = items.map((it) =>
    board(
      it.title,
      { w: 'fill', layout: 'column', gap: 0 },
      board('cells', { w: 'fill', layout: 'row', align: 'center' },
        board('Design', { w: 420, layout: 'column', pad: ['space.8', 'space.10'] }, text('name', it.title, { style: 'font-strong', color: 'color.text', w: 'fill' }), text('source', it.source.split(', ').map((s) => s.replace(/^.*\//, '')).join(', '), { style: 'mono-value', color: 'color.muted', w: 'fill' })),
        board('Page', { w: 260, layout: 'row', pad: ['space.8', 'space.10'] }, text('page', it.page, { style: 'font-cell', color: 'color.text', w: 'fill' })),
        board('Status', { w: 300, layout: 'row', pad: ['space.8', 'space.10'] }, instance(pick(statusSet, { Status: it.status }), {})),
        board('Decisions', { w: 'fill', layout: 'row', pad: ['space.8', 'space.10'] }, text('decisions', it.decisions, { style: 'font-cell', color: 'color.text', w: 'fill' })),
      ),
      divider(),
    ),
  )
  return board(
    'Fonts · Overview',
    { w: 1600, h: 'auto', layout: 'column', gap: 'space.16', pad: 'space.40', radius: 'radius.card', fill: 'color.surface', stroke: { color: 'color.line', width: 'border.1' } },
    text('title', 'Claudia · font designs (E3.13, E3.3)', { style: 'design-title', color: 'color.text' }),
    text('intro', 'Every font design of Claudia in one place: what was agreed and built (Format ▸ Style ▸ Fonts… with the notice on opening, Replace…, Used by, Add font…, Add to server…, Server settings ▸ Fonts and Add fonts…), what was explored earlier, what was superseded, and the architecture pictures. Screens that were built are made of the design tokens and components (editable, switch the Scheme and App themes); the mock-ups and diagrams are their SVGs brought in as layers (editable vectors and texts); the three screenshots of slice f are pictures.', { style: 'design-text', color: 'color.text', w: 'fill' }),
    board('pages', { w: 'fill', layout: 'column', gap: 'space.4' }, text('head', 'Pages', { style: 'font-strong', color: 'color.text' }), ...pages.map(([p, what]) => text(p, `${p} — ${what}`, { style: 'design-text', color: 'color.text', w: 'fill' }))),
    board('statuses', { w: 'fill', layout: 'row', wrap: true, gap: 'space.8', align: 'center' }, text('head', 'Statuses:', { style: 'font-strong', color: 'color.text' }), ...Object.keys(STATUSES).map((Status) => instance(pick(statusSet, { Status }), {}))),
    board('table', { w: 'fill', layout: 'column', gap: 0 }, board('head', { w: 'fill', layout: 'column', gap: 0 }, board('cells', { w: 'fill', layout: 'row' }, col('Design', 420), col('Page', 260), col('Status', 300), col('Decisions', 'fill')), divider()), ...rows),
  )
}
