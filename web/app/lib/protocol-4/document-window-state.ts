// The state every document window draws, whatever its app, worked out from what its device session keeps (D3305): the
// document, the person, who is here, the history, the bar and how it stands with the devices. Nothing is kept twice: each is
// computed from the one place that has it. What a device has nothing of yet is empty.
import { computed, type ComputedRef } from 'vue'
import { DEFAULT_AI_MODE } from '../ai-mode'
import type { BaseState, Step } from '../window-state'
import type { DocumentWindowState } from './device-document-session'
import type { HistoryLine } from './history-log'
import { stepWords } from './history-words'
import { showsNotConnected } from './other-devices'
import { authorName, indicatorWords, lostDeviceBar, notConnectedBar, personName } from './window-words'

/** Fields of a state, each its value or worked out from one that is kept. `reactive` gives them as plain fields. */
export type Fields<State> = { [K in keyof State]: State[K] | ComputedRef<State[K]> }

/** A line of the history as the History & Chat panel draws it; a step is named by its id. */
function historyEntry({ step, author, origin, time, description }: HistoryLine): Step {
  const words = stepWords(description)
  return { revision: step, author: authorName(author), origin, time, label: words, summary: words }
}

/** The fields of a document window's state over `device`; `host` is where the device is. */
export function documentFields(device: DocumentWindowState, host: string): Fields<BaseState> {
  const people = computed(() => {
    const others = device.people.filter((p) => p.user !== device.me?.user)
    return others.filter((p, k) => others.findIndex((q) => q.user === p.user) === k).map((p) => ({ ...p, user: personName(p.user) }))
  })
  return {
    ...nothingYet(),
    app: device.app,
    host,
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
    entries: computed(() => device.historyLines.map(historyEntry)),
    bar: computed(() => {
      if (device.status === 'reconnecting') return lostDeviceBar()
      return device.status === 'open' && showsNotConnected(device) ? notConnectedBar() : ''
    }),
    linkWords: computed(() => indicatorWords(device.status, device)),
  }
}

/** What the window keeps by itself, and what a device has none of yet. */
function nothingYet() {
  return {
    aiMode: DEFAULT_AI_MODE,
    revision: null,
    presence: {},
    typing: [],
    chat: [],
    audit: [],
    consent: null,
    checkpoints: [],
    canUndo: false,
    canRedo: false,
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
    styles: {},
    palette: null,
    language: undefined,
  } satisfies Partial<BaseState>
}
