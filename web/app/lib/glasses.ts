// A person's glasses in a text (E17.6, E17.3; D1840, D1841, D1842, D1851, D1857): which she wears, the glosses her
// window was sent, and where her choice is kept. Glosses are hers alone and never part of the document: the server reads
// the text after an edit pauses and sends her window a `glosses` event per paragraph whose glosses changed for her.
//
// Each event carries the paragraph's text it was read from (offsets in code points of that text). A gloss is drawn only
// while the paragraph still says exactly that, and nothing of hers is unsent there: her typing runs ahead of the server
// by up to a word, and a gloss on words that moved would mark the wrong ones (D1841: late results are dropped).
//
// Where her choice is kept (D1857): an owner or editor's private notes keep it (the server answers `kept: "document"`);
// for a viewer, or a server without private notes (`kept: "browser"`), this browser keeps it, as AI mode is kept. This
// browser keeps a copy in the first case too: a window that reconnects without logging in again (the server was
// restarted) has no key to her private notes, and puts on what the copy says instead of taking her glasses off.
import { reactive } from 'vue'
import { safeStorage } from './storage'
import { languageName } from './language-data'
import { unitOf, type Pos } from './paragraphs'

/** A gloss as the server sends it: offsets are code points of the paragraph's text it was read from. */
export interface WireGloss {
  glasses: string
  start: number
  end: number
  words: string
  kind: string
  note: { template: string; params: Record<string, string | number> }
  language: string | null
  degree: number | null
  alternatives: boolean
  /** the step taking it is, for a gloss whose remedy is no other word: the paragraph gloss's "Set its language to
   *  English" (E17.7), sent as the menu would send it; `null` for the others */
  action?: GlossAction | null
}

/** What taking a gloss does when it is a step rather than a word (E17.7). */
export interface GlossAction {
  label: { template: string; params: Record<string, string | number> }
  method: string
  params: Record<string, unknown>
}

/** The glosses of one paragraph, as the server last sent them, with the text they were read from. */
export interface GlossFrame {
  paragraph: string
  text: string
  glosses: WireGloss[]
}

/** A gloss as the editor draws it: offsets in the page's own units (UTF-16), with its paragraph and an id. */
export interface GlossView extends WireGloss {
  id: string
  paragraph: string
  /** where the words are as the server counts (code points): what a dismissal and the alternatives name */
  at: { start: number; end: number }
}

/** What a dismissal names (D1842): it lapses when the words at that place change. */
export interface Dismissal {
  glasses: string
  paragraph: string
  start: number
  end: number
  words: string
}

/** The one pair of glasses there is yet; readability, prose and the thesaurus come with their stories. */
export const SPELLING = 'spelling'

/** A gloss over a whole paragraph ("This paragraph seems to be English", E17.7): it has a tick beside the paragraph and
 * no underline, so that the glosses of its words stay visible. */
export function isParagraphGloss(gloss: Pick<WireGloss, 'kind'>): boolean {
  return gloss.kind === 'language'
}

/** The glosses of `frame`, in the units the page counts in. */
export function viewsOf(frame: GlossFrame): GlossView[] {
  return frame.glosses.map((g) => ({
    ...g,
    id: `${frame.paragraph}:${g.glasses}:${g.start}:${g.words}`,
    paragraph: frame.paragraph,
    at: { start: g.start, end: g.end },
    start: unitOf(frame.text, g.start),
    end: unitOf(frame.text, g.end),
  }))
}

/** Every gloss to draw now: of each paragraph whose text is still what it was read from, and where nothing of hers is
 * waiting to be sent; in the order of the text. */
export function glossesToDraw(
  frames: Record<string, GlossFrame>,
  paragraphs: { id: string; text: string }[],
  unsent: (paragraph: string) => boolean,
): GlossView[] {
  const out: GlossView[] = []
  for (const p of paragraphs) {
    const frame = frames[p.id]
    if (!frame || frame.text !== p.text || unsent(p.id)) continue
    out.push(...viewsOf(frame).sort((a, b) => a.start - b.start))
  }
  return out
}

/** The glosses that cover `pos` (the word up to the paragraph, D1851), or touch it from either side; a word's first. */
export function glossesAt(glosses: GlossView[], pos: Pos): GlossView[] {
  const here = glosses.filter((g) => g.paragraph === pos.paragraph && g.start <= pos.offset && pos.offset <= g.end)
  return [...here.filter((g) => !isParagraphGloss(g)), ...here.filter(isParagraphGloss)]
}

/** The gloss after (`1`) or before (`-1`) `pos` in the order of the text, around the end (Alt+F7, D1851); `null` for
 * none. `order` gives a paragraph's place in the text. */
export function nextGloss(glosses: GlossView[], pos: Pos | null, dir: 1 | -1, order: (paragraph: string) => number): GlossView | null {
  if (!glosses.length) return null
  const rank = (g: GlossView) => [order(g.paragraph), g.start] as const
  const sorted = [...glosses].sort((a, b) => rank(a)[0] - rank(b)[0] || rank(a)[1] - rank(b)[1])
  if (!pos) return dir === 1 ? sorted[0]! : sorted[sorted.length - 1]!
  const here = [order(pos.paragraph), pos.offset] as const
  const after = (g: GlossView) => rank(g)[0] > here[0] || (rank(g)[0] === here[0] && rank(g)[1] > here[1])
  const before = (g: GlossView) => rank(g)[0] < here[0] || (rank(g)[0] === here[0] && g.end < here[1])
  if (dir === 1) return sorted.find(after) ?? sorted[0]!
  return [...sorted].reverse().find(before) ?? sorted[sorted.length - 1]!
}

/** The dismissal of `gloss` (D1842). */
export function dismissalOf(gloss: GlossView): Dismissal {
  return { glasses: gloss.glasses, paragraph: gloss.paragraph, start: gloss.at.start, end: gloss.at.end, words: gloss.words }
}

/** What a gloss says, in the reader's own language: its note's template from the catalog, the language named by the
 * browser ("German", "Deutsch") as Help ▸ About names it. */
export function noteOf(gloss: Pick<WireGloss, 'note' | 'language'>, translate: (template: string, params?: Record<string, string | number>) => string, locale: string): string {
  const params = { ...gloss.note.params, ...(gloss.language ? { language: languageName(gloss.language, locale) } : {}) }
  return translate(gloss.note.template, params) // a template of the server's, in the catalog from its Python side
}

/** The words of a gloss's action ("Set its language to English", E17.7), said as its note is; `null` for none. */
export function actionOf(gloss: Pick<WireGloss, 'action' | 'language'>, translate: (template: string, params?: Record<string, string | number>) => string, locale: string): string | null {
  return gloss.action ? noteOf({ note: gloss.action.label, language: gloss.language }, translate, locale) : null
}

// ---------------------------------------------------------------------------- kept in this browser (D1857)
export type GlassesStorage = { getItem(key: string): string | null; setItem(key: string, value: string): void }

/** One key per server and document, as AI mode's. */
export function glassesKey(host: string, doc: string): string {
  return `claudia.glasses.${JSON.stringify([host, doc])}`
}

/** What this browser keeps of her glasses in a document; nothing kept, or anything else, is none on. */
export function readKept(host: string, doc: string, storage: GlassesStorage = safeStorage()): { on: string[]; dismissed: Dismissal[] } {
  try {
    const data = JSON.parse(storage.getItem(glassesKey(host, doc)) ?? 'null') as { on?: unknown; dismissed?: unknown } | null
    const on = Array.isArray(data?.on) ? data.on.filter((n): n is string => typeof n === 'string') : []
    const dismissed = Array.isArray(data?.dismissed) ? (data.dismissed as Dismissal[]).filter(isDismissal) : []
    return { on, dismissed }
  } catch {
    return { on: [], dismissed: [] }
  }
}

export function storeKept(host: string, doc: string, kept: { on: string[]; dismissed: Dismissal[] }, storage: GlassesStorage = safeStorage()): void {
  storage.setItem(glassesKey(host, doc), JSON.stringify(kept))
}

function isDismissal(d: unknown): d is Dismissal {
  const x = d as Dismissal
  return !!x && typeof x.glasses === 'string' && typeof x.paragraph === 'string' && typeof x.words === 'string' && Number.isInteger(x.start) && Number.isInteger(x.end)
}

// ---------------------------------------------------------------------------- the store of a window
/** What a window's glasses need of its session. */
export interface GlassesLink {
  readonly state: { me: { role: string }; host: string; doc: string; glosses: Record<string, GlossFrame> }
  glassesState(): Promise<{ on: string[]; dismissed: Dismissal[]; kept: 'document' | 'browser' } | false>
  wearGlasses(on: string[], dismissed: Dismissal[]): Promise<boolean>
  glossAlternatives(gloss: GlossView): Promise<string[]>
  dismissGloss(gloss: GlossView): Promise<boolean>
}

export interface GlassesStore {
  readonly state: { on: string[]; kept: 'document' | 'browser' | null; dismissed: Dismissal[]; alternatives: Record<string, string[] | 'loading'> }
  /** Read what she wears here, and put it on (when the document opens). */
  load(): Promise<void>
  wearing(name: string): boolean
  /** Put a pair of glasses on, or take it off (F7 for spelling): taking it off drops what was dismissed with it. */
  toggle(name: string): Promise<void>
  dismiss(gloss: GlossView): Promise<void>
  /** The alternatives of a gloss, worked out by the server when asked (D1841); kept while the gloss stands. */
  alternatives(gloss: GlossView): Promise<string[]>
}

const stores = new WeakMap<GlassesLink, GlassesStore>()

/** The glasses of the window of `session`. `storage` is this browser's, for a test to replace. */
export function glassesOf(session: GlassesLink, storage: GlassesStorage = safeStorage()): GlassesStore {
  const known = stores.get(session)
  if (known) return known
  const state = reactive({ on: [] as string[], kept: null as 'document' | 'browser' | null, dismissed: [] as Dismissal[], alternatives: {} as Record<string, string[] | 'loading'> })
  const keep = () => {
    if (state.kept !== null) storeKept(session.state.host, session.state.doc, { on: state.on, dismissed: state.dismissed }, storage)
  }
  const wear = async (on: string[]) => {
    if (await session.wearGlasses(on, state.dismissed)) state.on = on
  }
  // one toggle after the other: a second F7 before the first is answered starts from what the first left
  let toggling: Promise<void> = Promise.resolve()
  const store: GlassesStore = {
    state,
    async load() {
      const answer = await session.glassesState()
      if (answer === false) return
      state.kept = answer.kept
      const kept = answer.kept === 'browser' ? readKept(session.state.host, session.state.doc, storage) : answer
      state.dismissed = kept.dismissed
      if (kept.on.length) await wear(kept.on)
      keep() // the copy in this browser follows what her private notes say
    },
    wearing: (name) => state.on.includes(name),
    toggle(name) {
      toggling = toggling.then(async () => {
        const on = state.on.includes(name) ? state.on.filter((n) => n !== name) : [...state.on, name]
        if (!on.includes(name)) state.dismissed = state.dismissed.filter((d) => d.glasses !== name)
        await wear(on)
        keep()
      })
      return toggling
    },
    async dismiss(gloss) {
      if (await session.dismissGloss(gloss)) {
        state.dismissed = [...state.dismissed, dismissalOf(gloss)]
        keep()
      }
    },
    async alternatives(gloss) {
      const known = state.alternatives[gloss.id]
      if (Array.isArray(known)) return known
      state.alternatives[gloss.id] = 'loading'
      const found = gloss.alternatives ? await session.glossAlternatives(gloss) : []
      state.alternatives[gloss.id] = found
      return found
    },
  }
  stores.set(session, store)
  return store
}
