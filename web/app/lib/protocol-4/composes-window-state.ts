// The state the composes window draws, worked out from what its device session keeps (E18.2): the text view's drawn
// characters as the editor's paragraphs, the caret in them, who is here, what others do, the bar and the notes. Nothing
// is kept twice: each is computed from the one place that has it. What a device has nothing of yet is empty.
import { computed, reactive, type ComputedRef } from 'vue'
import { DEFAULT_AI_MODE } from '../ai-mode'
import { translate as t } from '../i18n'
import type { Paragraph } from '../paragraphs'
import type { StyleView } from '../style-css'
import type { Step, TextState } from '../window-state'
import type { ComposesWindowState } from './device-composes-session'
import { editorMarks } from './editor-marks'
import type { HistoryLine } from './history-log'
import { stepWords } from './history-words'
import { markSourcesOf } from './mark-sources'
import { showsNotConnected } from './other-devices'
import type { ParagraphPlaces } from './paragraph-places'
import { windowMarks } from './window-marks'
import { alsoWroteNote, authorName, indicatorWords, lostDeviceBar, notConnectedBar, personName, stepNoteWords, textNoteWords } from './window-words'

/** The one style there is: every paragraph has it until styles are built. */
export const BODY_TEXT = 'body'

function bodyText(): StyleView {
  return { id: BODY_TEXT, name: t('Body text'), purpose: t('the running text'), based_on: null, css: {}, computed: {}, resolved: {}, to_name: false, origin: 'builtin', kind: 'paragraph', heading: null }
}

/** A line of the history as the History & Chat panel draws it; a step is named by its id. */
function historyEntry({ step, author, origin, time, description }: HistoryLine): Step {
  const words = stepWords(description)
  return { revision: step, author: authorName(author), origin, time, label: words, summary: words }
}

/** The window's state over `device`, with the paragraphs and places of `places`. */
export function composesWindowState(device: ComposesWindowState, places: ParagraphPlaces, host: string): TextState {
  const paragraphs = computed((): Paragraph[] =>
    places.draw(device.paragraphs).map(({ key, text }) => ({ id: key, style: BODY_TEXT, text, runs: [] })),
  )
  /** The place `at` drawn characters from the start, in the paragraphs drawn now. */
  const place = (at: number) => (paragraphs.value.length ? places.placeAt(at) : null)
  const people = computed(() => {
    const others = device.people.filter((p) => p.user !== device.me?.user)
    return others.filter((p, k) => others.findIndex((q) => q.user === p.user) === k).map((p) => ({ ...p, user: personName(p.user) }))
  })
  const fromDevice = {
    doc: computed(() => device.doc),
    name: computed(() => device.name),
    status: computed(() => device.status),
    error: computed(() => device.error),
    fileLost: computed(() => device.fileLost),
    out: computed(() => device.out),
    peopleChanges: computed(() => device.peopleChanges),
    branch: computed(() => device.branch),
    me: computed(() => ({ user: device.me?.user ?? '', role: device.me?.role ?? 'viewer', color: device.me?.color ?? '' })),
    people,
    paragraphs,
    selection: computed(() => {
      const anchor = place(device.markAt)
      const focus = place(device.caretAt)
      return anchor && focus ? { anchor, focus } : null
    }),
    textReady: computed(() => device.textReady),
    others: computed(() => {
      if (!device.me || !paragraphs.value.length) return { words: [], carets: [], previews: [] }
      return editorMarks(windowMarks(device.paragraphs, markSourcesOf(device, device.me)), places)
    }),
    entries: computed(() => device.historyLines.map(historyEntry)),
    bar: computed(() => {
      if (device.status === 'reconnecting') return lostDeviceBar()
      return device.status === 'open' && showsNotConnected(device) ? notConnectedBar() : ''
    }),
    linkWords: computed(() => indicatorWords(device.status, device)),
    textNotes: computed(() => ({
      text: device.note ? textNoteWords(device.note) : '',
      steps: device.stepNotes.map((note) => ({ key: `${note.kind} ${note.step}`, text: stepNoteWords(note) })),
      alsoWrote: device.alsoWrote.map((note) => ({ key: note.branch, text: alsoWroteNote(note) })),
    })),
    styles: computed(() => ({ [BODY_TEXT]: bodyText() })),
  } satisfies { [K in keyof TextState]?: ComputedRef<TextState[K]> }
  // `reactive` gives each computed value as the plain field the components read
  return reactive({ ...nothingYet(host), ...fromDevice }) as TextState
}

/** What the window keeps by itself, and what a device has none of yet. */
function nothingYet(host: string): Omit<TextState, 'doc' | 'status' | 'error' | 'me' | 'branch' | 'people' | 'paragraphs' | 'selection' | 'styles' | 'entries'> {
  return {
    app: 'composes',
    host,
    aiMode: DEFAULT_AI_MODE,
    revision: null,
    presence: {},
    typing: [],
    chat: [],
    audit: [],
    consent: null,
    checkpoints: [],
    // Undo is offered, so that it can say that it is not in this build yet instead of that there is nothing to undo
    canUndo: true,
    canRedo: true,
    undoLabel: '',
    redoLabel: '',
    notice: null,
    branches: [],
    restoreProposal: null,
    restorePolicy: 'consensus',
    replay: null,
    preview: null,
    renamed: {},
    pointed: null,
    wayBack: null,
    scrollBack: null,
    containerTypes: [],
    containers: {},
    renderOutcomes: {},
    fontsDrawn: 0,
    fontsChanged: 0,
    fontsGetting: {},
    objects: {},
    order: {},
    images: {},
    shapes: {},
    palette: null,
    language: undefined,
    styleModel: null,
    lists: [],
    schemes: [],
    proposals: [],
    pending: null,
    sending: null,
    page: null,
    bibliography: [],
    library: [],
    selectedObject: null,
    editingObject: null,
    tables: {},
    box: null,
    glosses: {},
  }
}
