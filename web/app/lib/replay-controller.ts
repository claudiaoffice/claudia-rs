// Replaying a document's history (D551): the playhead over the history and the chat, the views loaded for the step it
// is on (always the last one asked for, never a queue of them), the places changed since (D553), and back to the
// present. `BaseSession` owns one; the views follow a step through its `followReplay` hook.
import type { ChatMessage, ReplayState, Step } from './base-session'
import type { Call, LinkLike, Region } from './protocol'
import { nearest, PastLink, step as stepRow, timeline, type Filter, type Item } from './replay'

/** What the replay needs of the session. */
export interface ReplayHost {
  /** The session's state (it is made after its helpers). */
  state(): { replay: ReplayState | null; preview: unknown; status: string; entries: Step[]; chat: ChatMessage[]; renamed: Record<string, string> }
  /** The connection: while a replay runs it is the past one this controller makes. */
  link(): LinkLike
  /** Load what the app shows, for the step being looked at (or the present). */
  loadApp(): Promise<void>
  /** Keep a task in the session's books (`settled` waits for it). */
  track<T>(task: Promise<T>): Promise<T>
  /** Tell the person what went wrong. */
  explain(error: unknown): void
  /** Ask for something; `false` after telling the person why not. */
  asked(...call: Call): Promise<boolean>
  /** The views go to what a step touched. */
  follow(focus: Region[]): void
}

/** The key of a row of the history: `c:<revision>` for a change, `m:<number>` for a chat message. */
export const rowKey = (item: Item): string => (item.kind === 'change' ? `c:${item.revision}` : `m:${item.number}`)

export class ReplayController {
  /** The past connection, while a replay runs. */
  private pastLink: PastLink | null = null
  /** The step the views are being loaded for (the playhead's own moves on as soon as the person steps again). */
  private shown = ''
  /** The step the playhead last went to, until the views show it. */
  private wanted: string | null = null
  private pump: Promise<void> | null = null

  constructor(private readonly host: ReplayHost) {}

  /** The connection to the past, over `link`, at the step being loaded. */
  past(link: LinkLike): LinkLike {
    return (this.pastLink ??= new PastLink(link, () => this.shown))
  }

  /** The rows of the history as the replay's filter shows them. */
  items(): Item[] {
    const s = this.host.state()
    return timeline(s.entries, s.chat, s.replay?.filter ?? 'all')
  }

  /** Which row the playhead is on, `-1` when it is on none. */
  index(): number {
    const row = this.host.state().replay?.row
    return this.items().findIndex((i) => rowKey(i) === row)
  }

  /** Start looking at the document as it was, at `revision` or at its latest change. */
  async start(revision?: string): Promise<void> {
    const s = this.host.state()
    if (s.replay || s.preview || s.status !== 'open' || s.entries.length === 0) return
    const items = timeline(s.entries, s.chat, 'all')
    const at = revision ? nearest(items, revision) : items.findLastIndex((i) => i.kind === 'change')
    const latest = s.entries.at(-1)!.revision
    s.replay = { filter: 'all', row: rowKey(items[at]!), revision: latest, follow: true, newer: 0, loading: false, focus: [], differences: false, changed: [], changedMore: false }
    this.pastLink = null
    this.shown = latest
    await this.go(at)
  }

  /** Move the playhead `by` rows (or, with `unit: 'author'`, runs of rows by one person). */
  async step(by: 1 | -1, unit: 'row' | 'author' = 'row'): Promise<void> {
    if (!this.host.state().replay) return
    const items = this.items()
    const here = this.index()
    await this.go(stepRow(items, here < 0 ? items.length - 1 : here, by, unit))
  }

  /** Move the playhead to row `index`; the views catch up with the last place it was told to go to. */
  async go(index: number): Promise<void> {
    const s = this.host.state()
    const items = this.items()
    if (!s.replay || items.length === 0) return
    const item = items[Math.min(Math.max(index, 0), items.length - 1)]!
    s.replay.row = rowKey(item)
    this.wanted = item.state ?? s.entries[0]!.revision
    await this.catchUp()
  }

  /** Move the playhead to the row nearest `revision`. */
  goNear(revision: string): Promise<void> {
    return this.go(nearest(this.items(), revision))
  }

  /** Visit only the changes, only the conversation, or both; the playhead stays where it is, or at the nearest change. */
  setFilter(filter: Filter): void {
    const r = this.host.state().replay
    if (!r) return
    r.filter = filter
    const items = this.items()
    if (items.some((i) => rowKey(i) === r.row)) return
    const at = nearest(items, r.revision)
    if (at >= 0) r.row = rowKey(items[at]!)
  }

  /** Should the views go to what each step touched? Turning it on goes to what this one touched. */
  setFollow(follow: boolean): void {
    const r = this.host.state().replay
    if (!r) return
    r.follow = follow
    if (follow) this.host.follow(r.focus)
  }

  /** Mark, besides what the step changed, every place that changed after it (D553), or stop doing so. */
  async setDifferences(on: boolean): Promise<void> {
    const r = this.host.state().replay
    if (!r) return
    r.differences = on
    r.changed = []
    r.changedMore = false
    if (on) await this.loadDifferences(r.revision)
  }

  /** Propose going back to the document as it is at the step on show (D553): the same agreement as for a checkpoint,
   * from everybody connected as an owner or editor; what came after stays on a side line. */
  async proposeRestoreStep(): Promise<boolean> {
    const r = this.host.state().replay
    if (!r) return false
    return this.host.asked('propose_restore_step', { revision: r.revision })
  }

  /** Back to the present. */
  async end(): Promise<void> {
    if (!this.host.state().replay) return
    await this.stop()
    this.host.state().renamed = {}
    await this.host.track(this.host.loadApp())
  }

  /** Stop replaying once the step being loaded is in, without loading the present (the caller does what comes next). */
  async stop(): Promise<void> {
    const s = this.host.state()
    const r = s.replay
    if (!r) return
    this.wanted = r.revision // the step being loaded is the last
    await this.pump
    s.replay = null
    this.pastLink = null
    this.wanted = null
  }

  private catchUp(): Promise<void> {
    this.pump ??= this.loadWanted().finally(() => {
      this.pump = null
    })
    return this.pump
  }

  private async loadWanted(): Promise<void> {
    const s = this.host.state()
    while (s.replay && this.wanted !== null && this.wanted !== s.replay.revision) {
      const revision = this.wanted
      s.replay.loading = true
      this.shown = revision
      try {
        const [looked] = await Promise.all([this.host.link().request<{ focus: Region[] }>('peek_revision', { revision, state: false }), this.host.loadApp()])
        if (!s.replay) return
        s.replay.revision = revision
        s.replay.focus = looked.focus
        if (s.replay.follow) this.host.follow(looked.focus)
        if (s.replay.differences) await this.loadDifferences(revision)
      } catch (error) {
        if (s.replay) this.wanted = s.replay.revision // stay where the views are
        this.host.explain(error)
      }
    }
    if (s.replay) s.replay.loading = false
  }

  /** Ask where the document changed after `revision`, unless the playhead has moved on or the marking was turned off. */
  private async loadDifferences(revision: string): Promise<void> {
    const r = this.host.state().replay
    if (!r) return
    try {
      const found = await this.host.link().request<{ regions: Region[]; truncated: boolean }>('changes_since', { revision })
      if (this.host.state().replay !== r || !r.differences || r.revision !== revision) return
      r.changed = found.regions
      r.changedMore = found.truncated
    } catch (error) {
      if (this.host.state().replay === r) this.host.explain(error)
    }
  }
}
