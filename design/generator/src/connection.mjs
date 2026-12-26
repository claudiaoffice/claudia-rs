// The connection indicator of claudia (E18.3, Taiga task 1224 "I see who is here") for design/connection-indicator.penpot:
// the button in the top bar (ConnectionIndicator.vue), the dark panel it opens, and who is where in it.
//
// Everything is made of the tokens. The panel is dark in both schemes, as today: ink and paper never flip.
import { board, circle, component, instance, pick, rect, text, variantSet } from './model.mjs'
import { mix } from './fonts.mjs'
import { line, vector } from './library.mjs'
import { WHITE, hline } from './workspace.mjs'

const NOT_CONNECTED = 'Not connected to other devices: what you write is kept and shared when they are back'
export const WINDOW = { w: 640, h: 440 }
const PANEL = 330

/** The parts. `tokens` resolves the colours a stylesheet mixes (color-mix with paper). */
export function buildConnectionLibrary(tokens) {
  const paper = (percent) => mix(tokens, 'color.paper', percent, 'transparent')
  const c = { paper }

  // Connection / Person: who works in the document, in the top bar and in the panel (TopBar.vue .people li)
  c.person = variantSet(
    'Person',
    'Connection',
    { Person: ['Ana', 'Ben'], Look: ['top bar', 'reconnecting', 'panel'] },
    ({ Person, Look }) =>
      board(
        'Person',
        { w: 'size.avatar', h: 'size.avatar', layout: 'row', align: 'center', justify: 'center', radius: 'radius.pill', fill: Person === 'Ana' ? 'color.rose-dark' : 'color.iris', stroke: { color: Look === 'panel' ? 'color.ink' : 'color.surface', width: 'border.2' }, opacity: Look === 'reconnecting' ? 0.35 : undefined },
        text('letter', Person[0], { style: 'switch', color: WHITE }),
      ),
    { w: 400 },
  )

  // Connection / Indicator: the button (.health, 30x30); the ring says that its panel is open
  c.indicator = variantSet(
    'Indicator',
    'Connection',
    { State: ['connected', 'not connected'], Panel: ['closed', 'open'] },
    ({ State, Panel }) => {
      const on = State === 'connected'
      const ink = on ? 'color.teal' : 'color.apricot-dark'
      const bar = (name, x, y, h) => rect(name, { x: 3 + 7.5 + x * 0.75, y: 3 + 7.5 + y * 0.75, w: 2.25, h: h * 0.75, radius: 0.75, fill: ink })
      return board(
        'Indicator',
        { w: 36, h: 36 },
        circle('plate', { x: 3, y: 3, w: 30, h: 30, fill: mix(tokens, on ? 'color.teal' : 'color.apricot', on ? 12 : 28, 'transparent') }),
        bar('bar 1', 2, 12, 6),
        bar('bar 2', 8.5, 8, 10),
        bar('bar 3', 15, 3, 15),
        on ? null : vector('gap', 'M10 10 L26 26', 1, { stroke: line('color.surface', 4) }),
        on ? null : vector('strike', 'M10 10 L26 26', 1, { stroke: line(ink, 1.8) }),
        Panel === 'open' ? circle('ring', { w: 36, h: 36, stroke: { color: 'color.iris', width: 'border.2' } }) : null,
      )
    },
    { w: 400 },
  )

  // Connection / Device: a line of the panel, one device known to have the document
  const DEVICE = {
    'this device': ["Ana's laptop", 'This device · you', 'Ana'],
    'in use': ["Ben's laptop", 'Online · Ben is working in it', 'Ben'],
    online: ["Carla's desktop", 'Online · nobody has it open'],
    reconnecting: ["Ben's laptop", 'Connecting again…'],
    offline: ["Ben's tablet", 'Last here yesterday, 18:40'],
    'not met': ["Dora's laptop", 'Not met yet'],
  }
  const dot = (State) => {
    if (State === 'reconnecting') return circle('dot', { x: 0.5, y: 4.5, w: 9, h: 9, stroke: { color: 'color.apricot-light', width: 'border.2', align: 'center', style: 'dashed', dash: 4, dashGap: 2.4 } })
    if (State === 'offline' || State === 'not met') return circle('dot', { x: 1, y: 5, w: 'size.dot', h: 'size.dot', stroke: { ...paper(60), width: 1.6, align: 'center' } })
    return circle('dot', { x: 1, y: 5, w: 'size.dot', h: 'size.dot', fill: 'color.teal-light' })
  }
  c.device = variantSet(
    'Device',
    'Connection',
    { State: Object.keys(DEVICE) },
    ({ State }) => {
      const [name, says, who] = DEVICE[State]
      return board(
        'Device',
        { w: PANEL - 32, h: 'auto', layout: 'row', align: 'center', gap: 'space.12' },
        board('mark', { w: 10, h: 18, self: 'start' }, dot(State)),
        board('words', { w: 'fill', h: 'auto', layout: 'column', gap: 'space.1' }, text('name', name, { style: 'server-name', color: 'color.paper', w: 'fill' }), text('says', says, { style: 'hint', color: State === 'reconnecting' ? 'color.apricot-light' : paper(72), w: 'fill' })),
        who ? instance(pick(c.person, { Person: who, Look: 'panel' }), { nested: true }) : null,
      )
    },
    { w: 720 },
  )

  // Connection / Offline devices: the line that folds them away
  c.fold = variantSet(
    'Offline devices',
    'Connection',
    { List: ['folded', 'open'] },
    ({ List }) =>
      board(
        'Offline devices',
        { w: PANEL - 32, h: 'auto', layout: 'row', align: 'center', gap: 'space.12' },
        board('mark', { w: 10, h: 10 }, vector('chevron', List === 'open' ? 'M1 3 L5 7 L9 3' : 'M3 1 L7 5 L3 9', 1, { stroke: line('color.paper', 1.6) })),
        text('label', List === 'open' ? '3 offline devices' : '1 offline device', { style: 'server-name', color: paper(85), w: 'fill' }),
      ),
    { w: 720 },
  )

  // both stand on the dark panel, so their sets are dark too
  c.device.fill = c.fold.fill = 'color.ink'

  // Connection / Not connected: the bar under the top bar (window-words.ts notConnectedBar)
  c.bar = component(
    board('Not connected', { w: WINDOW.w, h: 'auto', layout: 'row', align: 'center', pad: ['space.8', 'space.16'], fill: mix(tokens, 'color.apricot', 28, 'color.surface') }, text('says', NOT_CONNECTED, { style: 'control', color: 'color.apricot-dark', w: 'fill' })),
    { name: 'Not connected', path: 'Connection' },
  )
  return c
}

/** The panel: how many devices, the devices, the offline ones folded, and a line of help. */
function panel(c, { head, devices, foot }) {
  return board(
    'Panel',
    { x: WINDOW.w - PANEL - 16, y: 52, w: PANEL, h: 'auto', layout: 'column', gap: 'space.14', pad: ['space.14', 'space.16'], radius: 'radius.panel', fill: 'color.ink', shadow: 'shadow.panel' },
    text('head', head, { style: 'h3', color: 'color.paper', w: 'fill' }),
    ...devices,
    rect('line', { w: 'fill', h: 'border.1', fill: c.paper(15) }),
    board('foot', { w: 'fill', h: 'auto', layout: 'column' }, ...foot.map((words) => text('line', words, { style: 'hint', color: c.paper(72), w: 'fill' }))),
  )
}

export function topBar(lib, c, people, connected) {
  return board(
    'Top bar',
    { w: WINDOW.w, h: 'size.top-bar', layout: 'row', align: 'center', gap: 'space.24', pad: [0, 'space.16'], fill: 'color.surface' },
    board('brand', { layout: 'row', align: 'center', gap: 'space.14' }, instance(lib.wordmark, {}), board('app', { layout: 'row', align: 'center', gap: 'space.7', pad: [0, 0, 0, 'space.14'] }, rect('divider', { abs: true, x: 0, y: 0, w: 'border.1', h: 22, fill: 'color.line' }), instance(pick(lib.appIcon, { App: 'composes', Size: '22' }), {}), text('name', 'composes', { style: 'app-name', color: 'color.text' }))),
    text('document', 'Thesis', { style: 'doc-title', color: 'color.text', w: 'fill' }),
    board('right', { layout: 'row', align: 'center', gap: 'space.11' }, board('people', { w: 28 + 22 * (people.length - 1), h: 'size.avatar' }, ...people.map(([Person, Look], i) => instance(pick(c.person, { Person, Look }), { x: 22 * i, y: 0 }))), instance(pick(c.indicator, { State: connected ? 'connected' : 'not connected', Panel: 'open' }), {})),
    hline('line', 51),
  )
}

/** One situation: its title, what it shows, and Ana's window with the panel open. */
function situation(lib, c, { title, note, people, connected, ...rest }) {
  const top = connected ? 52 : 52 + 32
  const lines = [0.9, 0.72, 0.99, 0.84, 0.95]
  const sheet = board(
    'Page',
    { x: 40, y: top + 24, w: WINDOW.w - 80, h: WINDOW.h - top - 24, fill: 'color.surface', stroke: { color: 'color.line', width: 'border.1' } },
    ...Array.from({ length: Math.floor((WINDOW.h - top - 70) / 24) }, (_, i) => rect('line', { x: 32, y: 32 + i * 24, w: 180 * lines[i % 5], h: 7, radius: 'radius.mark', fill: 'color.faint' })),
  )
  return board(
    title,
    { w: WINDOW.w, h: 'auto', layout: 'column', gap: 'space.14' },
    board('what', { w: 'fill', h: 'auto', layout: 'column', gap: 'space.4' }, text('title', title, { style: 'panel-title', color: 'color.text', w: 'fill' }), text('note', note, { style: 'control', color: 'color.muted', w: 'fill' })),
    board(
      'Window',
      { w: WINDOW.w, h: WINDOW.h, clip: true, radius: 'radius.row', fill: 'color.page', stroke: { color: 'color.line', width: 'border.1' } },
      sheet,
      connected ? null : instance(c.bar, { x: 0, y: 52 }),
      topBar(lib, c, people, connected),
      panel(c, rest),
    ),
  )
}

/** The board the owner agreed on 2026-12-23: four situations. */
export function connectionBoard(lib, c) {
  const device = (State, edit) => instance(pick(c.device, { State }), { w: 'fill', edit })
  const fold = (List) => instance(pick(c.fold, { List }), { w: 'fill' })
  const says = (name, words) => ({ name: { content: name }, says: { content: words } })
  const kept = ['What you write is kept and shared', 'when they are back.']
  const row = (name, ...kids) => board(name, { w: 'fill', h: 'auto', layout: 'row', gap: 'space.40' }, ...kids)
  return board(
    'Who is here',
    { w: 2 * WINDOW.w + 40 + 2 * 40, h: 'auto', layout: 'column', gap: 'space.40', pad: 'space.40', fill: 'color.surface' },
    board(
      'head',
      { w: 'fill', h: 'auto', layout: 'column', gap: 'space.8' },
      text('title', 'Who is here: the connection indicator', { style: 'dialog-title', color: 'color.text', w: 'fill' }),
      text('note', 'E18.3, task 1224. Ana clicks the indicator at the top right and sees the devices known to have this document. Offline ones are folded away.', { style: 'body', color: 'color.muted', w: 'fill' }),
    ),
    row(
      'together',
      situation(lib, c, { title: '1  Writing together', note: "The ring marks what Ana clicked. Everyone's circle stays beside it, as today.", people: [['Ana', 'top bar'], ['Ben', 'top bar']], connected: true, head: '4 devices are known to have this document', devices: [device('this device'), device('in use'), device('online'), fold('folded')], foot: ['Not encrypted between devices yet'] }),
      situation(lib, c, { title: '2  A short dropout, up to 20 seconds', note: "Both go on writing in the same text. Ben's circle is faded until Ben is back.", people: [['Ana', 'top bar'], ['Ben', 'reconnecting']], connected: false, head: '3 devices are known to have this document', devices: [device('this device'), device('reconnecting'), fold('folded')], foot: kept }),
    ),
    row(
      'apart',
      situation(lib, c, { title: '3  Apart for longer', note: "Ana has opened the offline devices. Dora's laptop has never connected to Ana's.", people: [['Ana', 'top bar']], connected: false, head: '4 devices are known to have this document', devices: [device('this device'), fold('open'), device('offline', says("Ben's laptop", 'Last here today, 14:32')), device('offline'), device('not met')], foot: kept }),
      situation(lib, c, { title: '4  Nobody else has it yet', note: 'No warning: nothing is wrong. The indicator stays calm.', people: [['Ana', 'top bar']], connected: true, head: '1 device is known to have this document', devices: [device('this device')], foot: ['Send it to someone with', 'File > Manage > Send Document…'] }),
    ),
  )
}
