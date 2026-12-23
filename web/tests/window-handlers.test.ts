// What the entries every document window has do (D1644): File, Undo and Redo, the clipboard, View, Preferences and Help,
// the same in the three apps. Where they stand and when they fit is the definition's; this is what they do.
import { describe, expect, it, vi } from 'vitest'
import { DEFINITIONS } from '~/lib/menus.generated'
import { handlerGaps } from '~/lib/menus/assemble'
import { documentWindowHandlers, sayingNotBuilt, windowHandlers, type DocumentWindow, type FrameApi, type WindowContext } from '~/lib/menus/window-handlers'

const t = (msgid: string, vars: Record<string, string | number> = {}) =>
  msgid.replace(/\{(\w+)\}/g, (_, name: string) => String(vars[name] ?? `{${name}}`))

function context(over: Partial<WindowContext> = {}): WindowContext {
  return {
    t,
    open: vi.fn(),
    leave: vi.fn(),
    print: vi.fn(),
    history: { undo: vi.fn(), redo: vi.fn(), undoLabel: () => '', redoLabel: () => '' },
    paste: vi.fn(),
    search: vi.fn(),
    panel: { open: () => true, toggle: vi.fn() },
    replay: { start: vi.fn(), notNow: () => null },
    back: vi.fn(),
    theme: { on: () => false, toggle: vi.fn() },
    ask: vi.fn(),
    help: vi.fn(),
    language: { current: () => 'en', choose: vi.fn() },
    ...over,
  }
}

describe('the entries every window has', () => {
  it('[must not break: E5.4] opens the About dialog from Help ▸ About, in every app (the shells send help.about)', () => {
    const c = context()
    windowHandlers(c)['help.about']!.run()
    expect(c.open).toHaveBeenCalledWith('about')
  })

  // UX-98: hand over, accept and leave had no entry since the workbook made them one dialog
  it('opens the My Role dialog from File ▸ Manage ▸ My Role…', () => {
    const c = context()
    windowHandlers(c)['file.manage.my-role']!.run()
    expect(c.open).toHaveBeenCalledWith('my-role')
  })

  it('names what Undo and Redo would take back or do again', () => {
    const handlers = windowHandlers(context({ history: { undo: vi.fn(), redo: vi.fn(), undoLabel: () => 'Add Container', redoLabel: () => '' } }))
    expect(handlers['edit.undo']!.label!()).toBe('Undo Add Container')
    expect(handlers['edit.redo']!.label!()).toBe('Redo')
  })

  it('gives Copy and Share… a sentence of their own for who may not (D1640, D1650)', () => {
    const handlers = windowHandlers(context())
    expect(handlers['edit.copy']!.why).toEqual({ role: 'Only editors and owners can copy from this document.' })
    expect(handlers['file.manage.share']!.why).toEqual({ role: 'Only an owner can share this document.' })
  })

  it('names each language by its own name, ticks the one in use, and chooses it', () => {
    const c = context({ language: { current: () => 'de', choose: vi.fn() } })
    const handlers = windowHandlers(c)
    expect([handlers['config.language.de']!.label!(), handlers['config.language.de']!.checked!()]).toEqual(['Deutsch', true])
    expect(handlers['config.language.en']!.checked!()).toBe(false)
    handlers['config.language.en']!.run()
    expect(c.language.choose).toHaveBeenCalledWith('en')
  })

  it('has no handler for an action no app has', () => {
    const ids = new Set(Object.values(DEFINITIONS).flatMap((app) => [...collect(app)]))
    for (const id of Object.keys(windowHandlers(context()))) expect(ids.has(id), id).toBe(true)
    // and an app's gaps are only its own entries
    expect(handlerGaps(DEFINITIONS.composes, windowHandlers(context())).unknown).toEqual([])
  })
})

function collect(app: (typeof DEFINITIONS)['composes']): Set<string> {
  const ids = new Set<string>()
  for (const menu of [...app.menus, ...app.contexts]) {
    for (const section of menu.sections) for (const placed of section) for (const entry of 'items' in placed ? placed.items : [placed]) ids.add(entry.id)
  }
  return ids
}

describe('the window entries of a document frame [must not break: E11.9]', () => {
  // The three workspaces built these from their frame by hand, three times; now one builder does it for all.
  function frame(over: Partial<FrameApi> = {}): FrameApi {
    return {
      openDialog: vi.fn(),
      isPanelOpen: () => false,
      togglePanel: vi.fn(),
      replayHistory: vi.fn(),
      openHelp: vi.fn(),
      ask: vi.fn(),
      isScrapbookOpen: () => true,
      toggleScrapbook: vi.fn(),
      jot: vi.fn(async () => {}),
      pinToSelection: vi.fn(async () => {}),
      ...over,
    }
  }
  const state = () => ({ canUndo: true, undoLabel: 'Add Row', canRedo: false, redoLabel: 'Remove Row', entries: [{}], status: 'open' })
  function window(over: Partial<DocumentWindow> = {}): DocumentWindow & { shown: FrameApi } {
    const shown = frame()
    return {
      t,
      frame: () => shown,
      session: { undo: vi.fn(), redo: vi.fn(), goBack: vi.fn(), state: state() },
      leave: vi.fn(),
      print: vi.fn(),
      paste: vi.fn(),
      search: vi.fn(),
      theme: { dark: () => true, toggle: vi.fn() },
      locale: { value: 'de' },
      choose: vi.fn(),
      shown,
      ...over,
    }
  }

  it('opens the frame’s dialogs, panel, help, chat and scrapbook', () => {
    const w = window()
    const handlers = documentWindowHandlers(w)
    handlers['file.download']!.run()
    handlers['view.panel']!.run()
    handlers['help.docs']!.run()
    handlers['tools.ask']!.run()
    handlers['edit.jot']!.run()
    handlers['view.replay']!.run()
    expect(w.shown.openDialog).toHaveBeenCalledWith('download')
    expect(w.shown.togglePanel).toHaveBeenCalled()
    expect(w.shown.openHelp).toHaveBeenCalledWith('docs')
    expect(w.shown.ask).toHaveBeenCalledWith('@ai ')
    expect(w.shown.jot).toHaveBeenCalled()
    expect(w.shown.replayHistory).toHaveBeenCalled()
    expect([handlers['view.panel']!.checked!(), handlers['view.scrapbook']!.checked!()]).toEqual([false, true])
  })

  it('undoes and redoes in the session and names only what can be undone or redone now', () => {
    const w = window()
    const handlers = documentWindowHandlers(w)
    handlers['edit.undo']!.run()
    handlers['view.back']!.run()
    expect(w.session.undo).toHaveBeenCalled()
    expect(w.session.goBack).toHaveBeenCalled()
    expect([handlers['edit.undo']!.label!(), handlers['edit.redo']!.label!()]).toEqual(['Undo Add Row', 'Redo'])
  })

  it('leaves the app’s own: closing, printing, pasting and searching; the theme and the language', () => {
    const w = window()
    const handlers = documentWindowHandlers(w)
    handlers['file.new']!.run()
    handlers['file.print']!.run()
    handlers['edit.paste']!.run()
    handlers['edit.search-replace']!.run()
    handlers['view.dark']!.run()
    handlers['config.language.en']!.run()
    expect(w.leave).toHaveBeenCalledWith({ startFresh: true })
    expect([w.print, w.paste, w.search, w.theme.toggle].every((f) => (f as ReturnType<typeof vi.fn>).mock.calls.length === 1)).toBe(true)
    expect(w.choose).toHaveBeenCalledWith('en')
    expect([handlers['view.dark']!.checked!(), handlers['config.language.de']!.checked!()]).toEqual([true, true])
  })

  it('offers Replay… only once there is history and the document is open', () => {
    expect(documentWindowHandlers(window())['view.replay']!.notNow!()).toBeNull()
    const empty = window({ session: { undo: vi.fn(), redo: vi.fn(), goBack: vi.fn(), state: { ...state(), entries: [] } } })
    expect(documentWindowHandlers(empty)['view.replay']!.notNow!()).toBe('There is no history to replay yet.')
    const closed = window({ session: { undo: vi.fn(), redo: vi.fn(), goBack: vi.fn(), state: { ...state(), status: 'closed' } } })
    expect(documentWindowHandlers(closed)['view.replay']!.notNow!()).toBe('There is no history to replay yet.')
  })

  it('takes the panel for open while the frame is not there yet', () => {
    const handlers = documentWindowHandlers(window({ frame: () => null }))
    expect(handlers['view.panel']!.checked!()).toBe(true)
    expect(handlers['view.scrapbook']!.checked!()).toBe(false)
    expect(() => handlers['file.download']!.run()).not.toThrow()
  })
})

describe('the entries of a window whose session cannot do everything yet (E18.2)', () => {
  const handlers = () => ({
    'file.close': { run: vi.fn() },
    'edit.undo': { run: vi.fn(), label: () => 'Undo', notNow: () => 'There is nothing to undo.', checked: () => true },
  })

  it('[must not break: E18.2] says that an entry is not built instead of doing it, and does not grey it', () => {
    const own = handlers()
    const notBuilt = vi.fn()
    const shown = sayingNotBuilt(own, { builtActions: new Set(['file.close']), notBuilt })
    shown['edit.undo']!.run()
    expect(notBuilt).toHaveBeenCalledOnce()
    expect(own['edit.undo'].run).not.toHaveBeenCalled()
    expect(shown['edit.undo']!.notNow).toBeUndefined()
    expect(shown['edit.undo']!.checked).toBeUndefined()
    expect(shown['edit.undo']!.label!()).toBe('Undo')
    expect(shown['file.close']).toBe(own['file.close'])
  })

  it('leaves the entries of a session that can do everything as they are', () => {
    const own = handlers()
    expect(sayingNotBuilt(own, {})).toBe(own)
  })
})
