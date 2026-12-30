// The state the composes window draws (E18.2): a document window's (`document-window-state.ts`), and its text's, worked out
// from what its device session keeps: the text view's drawn characters as the editor's paragraphs, the caret in them, what
// others do, and the notes. Nothing is kept twice.
import { computed, reactive } from 'vue'
import { translate as t } from '../i18n'
import type { Paragraph } from '../paragraphs'
import type { StyleView } from '../style-css'
import type { BaseState, TextState } from '../window-state'
import type { ComposesWindowState } from './device-composes-session'
import { documentFields, type Fields } from './document-window-state'
import { editorMarks } from './editor-marks'
import { markSourcesOf } from './mark-sources'
import type { ParagraphPlaces } from './paragraph-places'
import { windowMarks } from './window-marks'
import { alsoWroteNote, stepNoteWords, textNoteWords } from './window-words'

/** The one style there is: every paragraph has it until styles are built. */
export const BODY_TEXT = 'body'

function bodyText(): StyleView {
  return { id: BODY_TEXT, name: t('Body text'), purpose: t('the running text'), based_on: null, css: {}, computed: {}, resolved: {}, to_name: false, origin: 'builtin', kind: 'paragraph', heading: null }
}

/** The window's state over `device`, with the paragraphs and places of `places`. */
export function composesWindowState(device: ComposesWindowState, places: ParagraphPlaces, host: string): TextState {
  const paragraphs = computed((): Paragraph[] =>
    places.draw(device.paragraphs).map(({ key, text }) => ({ id: key, style: BODY_TEXT, text, runs: [] })),
  )
  /** The place `at` drawn characters from the start, in the paragraphs drawn now. */
  const place = (at: number) => (paragraphs.value.length ? places.placeAt(at) : null)
  const text = {
    ...noTextYet(),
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
    textNotes: computed(() => ({
      text: device.note ? textNoteWords(device.note) : '',
      steps: device.stepNotes.map((note) => ({ key: `${note.kind} ${note.step}`, text: stepNoteWords(note) })),
      alsoWrote: device.alsoWrote.map((note) => ({ key: note.branch, text: alsoWroteNote(note) })),
    })),
    objects: {},
    shapes: {},
    styles: computed(() => ({ [BODY_TEXT]: bodyText() })),
    // Undo is offered, so that it can say that it is not in this build yet instead of that there is nothing to undo
    canUndo: true,
    canRedo: true,
  } satisfies Fields<Omit<TextState, Exclude<keyof BaseState, 'styles' | 'objects' | 'shapes' | 'canUndo' | 'canRedo'>>>
  return reactive({ ...documentFields(device, host), ...text }) as TextState
}

/** What a device has none of yet in a text. */
function noTextYet() {
  return {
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
  } satisfies Partial<Omit<TextState, keyof BaseState>>
}
