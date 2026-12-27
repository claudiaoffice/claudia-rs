// What the entries every document window has do, whatever the app (D120's shared blocks, D1644): File, Undo and Redo,
// the clipboard, Search and Replace…, Format ▸ Style ▸ Fonts… (E3.13), History & Chat, the scrapbook (E16.7), Replay…, Back Where I Was, Dark
// Mode, Ask ai…, Preferences and Help. Each workspace adds its own handlers to these. Where an entry stands and when it
// fits is the definition's (`menus.generated.ts`); this only says what it does. The calls are `t('...')` on purpose, for
// `scripts/extract_i18n.py`.
import { copySelection, cutSelection } from '../clipboard'
import type { Translate } from '../fits/conditions'
import { LANGUAGES } from '../i18n'
import type { Handler, Handlers } from './assemble'

/** The dialogs the document window itself owns (`DocumentFrame.vue`); an app's own dialogs stay with the app. */
export type FrameDialog =
  | 'checkpoint'
  | 'share'
  | 'send'
  | 'shortcuts'
  | 'about'
  | 'my-role'
  | 'hand-over'
  | 'accept-owner'
  | 'leave'
  | 'change-password'
  | 'download'
  | 'export-format'
  | 'redact'
  | 'open'
  | 'open-file'
  | 'ai'
  | 'signing'
  | 'fonts'

/** What the shared entries need from the window they are in. */
export interface WindowContext {
  t: Translate
  /** Open one of the window's own dialogs. */
  open: (dialog: FrameDialog) => void
  /** Back to the documents; `startFresh` for File ▸ New. */
  leave: (opts?: { startFresh?: boolean }) => void
  /** File ▸ Print…: the print preview (D906). */
  print: () => void
  history: {
    undo: () => void
    redo: () => void
    /** What would be undone or redone, by name ("Add Container"); empty when there is nothing. */
    undoLabel: () => string
    redoLabel: () => string
  }
  /** Where pasted text goes is the app's. */
  paste: () => void
  search: () => void
  panel: { open: () => boolean; toggle: () => void }
  /** View ▸ Scrapbook, Edit ▸ Jot to Scrapbook…, Edit ▸ Pin to Selection (E16.7, D1119): the frame's (`frameScrapbook`). */
  scrapbook: ScrapbookActions
  /** View ▸ Replay…: `null` when it can start, else why not. */
  replay: { start: () => void; notNow: () => string | null }
  back: () => void
  theme: { on: () => boolean; toggle: () => void }
  ask: (text: string) => void
  help: (mode: 'how-to' | 'docs') => void
  language: { current: () => string; choose: (tag: string) => void }
}

/** What the scrapbook's entries do: the document frame has the panel. */
export interface ScrapbookActions {
  open: () => boolean
  toggle: () => void
  jot: () => void
  pin: () => void
}

/** The scrapbook's actions of a document frame, for an app's window context. */
export function frameScrapbook(
  frame: () => { isScrapbookOpen: () => boolean; toggleScrapbook: () => void; jot: () => Promise<void>; pinToSelection: () => Promise<void> } | null | undefined,
): ScrapbookActions {
  return {
    open: () => frame()?.isScrapbookOpen() ?? false,
    toggle: () => frame()?.toggleScrapbook(),
    jot: () => void frame()?.jot(),
    pin: () => void frame()?.pinToSelection(),
  }
}

/** What a document frame (`DocumentFrame.vue`) lets the app's menus do: its own dialogs, the panel, help, the chat and
 * the scrapbook. */
export interface FrameApi {
  openDialog(name: FrameDialog): unknown
  isPanelOpen(): boolean
  togglePanel(): void
  replayHistory(): void
  openHelp(mode?: 'how-to' | 'docs'): void
  ask(text?: string): void
  isScrapbookOpen(): boolean
  toggleScrapbook(): void
  jot(): Promise<void>
  pinToSelection(): Promise<void>
}

/** A document window: its frame, its session, and what stays the app's own. */
export interface DocumentWindow {
  t: Translate
  /** The frame, once it is mounted. */
  frame: () => FrameApi | null | undefined
  session: {
    undo(): unknown
    redo(): unknown
    goBack(): void
    state: { canUndo: boolean; undoLabel: string; canRedo: boolean; redoLabel: string; entries: readonly unknown[]; status: string }
  }
  leave: (opts?: { startFresh?: boolean }) => void
  print: () => void
  paste: () => void
  search: () => void
  /** `useTheme()`'s. */
  theme: { dark: () => boolean; toggle: () => void }
  /** `useI18n()`'s. */
  locale: { value: string }
  choose: (tag: string) => unknown
}

/** The window's entries of a document frame, the same in the three apps: the frame's dialogs, panel and help, the
 * session's history, and the app's own closing, printing, pasting and searching. */
export function documentWindowHandlers(w: DocumentWindow): Handlers {
  const { t, frame, session } = w
  const state = session.state
  return windowHandlers({
    t,
    open: (name) => void frame()?.openDialog(name),
    leave: w.leave,
    print: w.print,
    history: {
      undo: () => void session.undo(),
      redo: () => void session.redo(),
      undoLabel: () => (state.canUndo ? state.undoLabel : ''),
      redoLabel: () => (state.canRedo ? state.redoLabel : ''),
    },
    paste: w.paste,
    search: w.search,
    panel: { open: () => frame()?.isPanelOpen() ?? true, toggle: () => frame()?.togglePanel() },
    scrapbook: frameScrapbook(frame),
    replay: { start: () => frame()?.replayHistory(), notNow: () => (state.entries.length > 0 && state.status === 'open' ? null : t('There is no history to replay yet.')) },
    back: () => session.goBack(),
    theme: { on: w.theme.dark, toggle: w.theme.toggle },
    ask: (text) => frame()?.ask(text),
    help: (mode) => frame()?.openHelp(mode),
    language: { current: () => w.locale.value, choose: (tag) => void w.choose(tag) },
  })
}

export function windowHandlers(c: WindowContext): Handlers {
  const { t } = c
  const dialog = (name: FrameDialog): Handler => ({ run: () => c.open(name) })
  const languages: Record<string, Handler> = Object.fromEntries(
    LANGUAGES.map(([tag, autonym]) => [
      `config.language.${tag}`,
      // each language under its own name, never translated; choosing the one in use leaves it chosen
      { run: () => c.language.choose(tag), label: () => autonym, checked: () => c.language.current() === tag },
    ]),
  )
  return {
    'file.new': { run: () => c.leave({ startFresh: true }) },
    'file.open': dialog('open'),
    'file.open-file': dialog('open-file'),
    'file.save-as': dialog('checkpoint'),
    'file.download': dialog('download'),
    'file.print': { run: () => c.print() },
    // Share… has a sentence of its own for who may not (D1650)
    'file.manage.share': { ...dialog('share'), why: { role: t('Only an owner can share this document.') } },
    'file.manage.send': dialog('send'),
    'file.manage.change-password': dialog('change-password'),
    'file.manage.export': dialog('export-format'),
    'file.manage.redact': dialog('redact'),
    'file.manage.my-role': dialog('my-role'),
    'file.close': { run: () => c.leave() },
    'edit.undo': {
      run: () => c.history.undo(),
      label: () => (c.history.undoLabel() ? t('Undo {label}', { label: c.history.undoLabel() }) : t('Undo')),
    },
    'edit.redo': {
      run: () => c.history.redo(),
      label: () => (c.history.redoLabel() ? t('Redo {label}', { label: c.history.redoLabel() }) : t('Redo')),
    },
    // Copy has a sentence of its own for a viewer (D1640, D1650)
    'edit.copy': { run: () => copySelection(), why: { role: t('Only editors and owners can copy from this document.') } },
    'edit.cut': { run: () => cutSelection() },
    'edit.paste': { run: () => c.paste() },
    'edit.paste-as-plain': { run: () => c.paste() },
    'edit.search-replace': { run: () => c.search() },
    'format.fonts': dialog('fonts'),
    'view.panel': { run: () => c.panel.toggle(), checked: () => c.panel.open() },
    'view.scrapbook': { run: () => c.scrapbook.toggle(), checked: () => c.scrapbook.open() },
    'edit.jot': { run: () => c.scrapbook.jot() },
    'edit.pin': { run: () => c.scrapbook.pin() },
    'view.replay': { run: () => c.replay.start(), notNow: c.replay.notNow },
    'view.back': { run: () => c.back() },
    'view.dark': { run: () => c.theme.toggle(), checked: () => c.theme.on() },
    'tools.ask': { run: () => c.ask('@ai ') },
    'config.shortcuts': dialog('shortcuts'),
    'config.ai': dialog('ai'),
    'config.signing': dialog('signing'),
    ...languages,
    'help.how-to': { run: () => c.help('how-to') },
    'help.docs': { run: () => c.help('docs') },
    'help.about': dialog('about'),
  }
}

/** `handlers`, with what the window's session cannot do yet replaced by the sentence that says so: at the entry, before
 * a dialog opens that could do nothing. The entry is neither greyed nor left out for it. */
export function sayingNotBuilt(handlers: Handlers, session: { builtActions?: ReadonlySet<string>; notBuilt?(): void }): Handlers {
  const built = session.builtActions
  if (!built) return handlers
  const notBuilt = (handler: Handler): Handler => ({ run: () => session.notBuilt?.(), ...(handler.label ? { label: handler.label } : {}) })
  return Object.fromEntries(Object.entries(handlers).map(([id, handler]) => [id, built.has(id) ? handler : notBuilt(handler)]))
}

/** An entry this app shows and cannot do yet, greyed with the reason (View ▸ Who Wrote What outside composes). */
export function notYet(t: Translate): Handler {
  return { run: () => {}, notNow: () => t('This is not here yet.'), checked: () => false }
}
