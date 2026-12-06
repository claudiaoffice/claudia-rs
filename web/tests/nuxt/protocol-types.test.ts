// E3.2: what the web client sends is held to the server's own description of its protocol at compile time. This file
// lies in `tests/nuxt/`, which `nuxt typecheck` reads as well as vitest: each `@ts-expect-error` below is a request the
// server would refuse, and the type check fails the day the compiler lets one of them through.
// The key risk of E3.2: the web client and the server drift apart (a method, a parameter or an event renamed on one
// side), and nothing notices before a person's request is refused.

import { describe, expect, it } from 'vitest'
import { BaseSession } from '~/lib/base-session'
import type { ChatMessage, CheckpointInfo, Step } from '~/lib/base-session'
import { EVENT_NAMES, isEventName, type BranchInfo, type EventName, type LinkLike, type Result } from '~/lib/protocol'

/** Requests a session makes for itself, on the link. */
export function linkRequests(link: LinkLike) {
  void link.request('set_cells', { sheet: 's', cells: [] })
  void link.request('ping')
  void link.request('log', { limit: 20 })
  // @ts-expect-error a method the server does not have
  void link.request('set_cell', { sheet: 's', cells: [] })
  // @ts-expect-error a parameter the method does not take
  void link.request('set_cells', { sheet: 's', cells: [], sheets: [] })
  // @ts-expect-error a required parameter left out
  void link.request('set_cells', { sheet: 's' })
  // @ts-expect-error a parameter of the wrong type
  void link.request('set_cells', { sheet: 1, cells: [] })
  // @ts-expect-error no parameters, where some are required
  void link.request('set_cells')
  // @ts-expect-error `null` for a parameter whose default is not `null`
  void link.request('log', { limit: null })
}

/** What a method answers, where the server declares it (D1960), and where it does not. */
export async function answers(link: LinkLike) {
  const pinged = await link.request('ping')
  const revision: string | null = pinged.revision
  // @ts-expect-error a field the server does not send
  void pinged.revison
  const log = await link.request('log', { limit: 5 })
  const summary: string | undefined = log[0]?.summary
  // @ts-expect-error a declared answer is not typed again by the caller
  void link.request<number>('ping')
  const fonts = await link.request<{ fonts: string[] }>('fonts_in_document')
  return [revision, summary, fonts.fonts]
}

/** What an event carries, where the server declares it: known by the event's name. */
export function carried(link: LinkLike) {
  link.onEvent((...[name, data]) => {
    if (name === 'history') {
      const undo: boolean = data.can_undo
      // @ts-expect-error a field the event does not carry
      void data.can_undoo
      return undo
    }
  })
}

/** Requests a session makes for the person, through its one path (`write`, `attempt`, `changed`, `asked`). */
export abstract class SessionRequests extends BaseSession {
  probe() {
    void this.write('set_cells', { sheet: 's', cells: [] }, () => false)
    void this.attempt('undo')
    void this.changed('add_sheet', { name: 'Sheet 2' })
    void this.asked('lock', { regions: [] })
    // @ts-expect-error a method the server does not have
    void this.write('set_cell', { sheet: 's', cells: [] })
    // @ts-expect-error a parameter the method does not take
    void this.attempt('undo', { steps: 2 })
    // @ts-expect-error a required parameter left out
    void this.changed('add_sheet', {})
    // @ts-expect-error a parameter of the wrong type
    void this.asked('lock', { regions: 'A1' })
  }
}

/** What a link hands its listeners is an event a server sends. */
export function listens(link: LinkLike) {
  link.onEvent((...[name]) => {
    switch (name) {
      case 'history':
        return
      // @ts-expect-error an event no app sends
      case 'histories':
        return
    }
  })
}

/** An event name is one the server sends. */
export function events(name: EventName) {
  switch (name) {
    case 'command':
      return 1
    // @ts-expect-error an event no app sends
    case 'commands':
      return 2
  }
}

/** `true` when `A` and `B` name the same fields: a field the server adds or drops shows on the web client's side. */
type SameFields<A, B> = [Exclude<keyof A, keyof B>, Exclude<keyof B, keyof A>] extends [never, never] ? true : false

/** The web client's own types of what the server answers have the fields the server declares, no more and no fewer.
 *  (`Step` and `ChatMessage` keep their own fields, which say more; a `Step` is also built from a `command` event.) */
export const answersAsDeclared: [
  SameFields<Step, Result<'log'>[number]>,
  SameFields<ChatMessage, Result<'chat_log'>[number]>,
  SameFields<CheckpointInfo, Result<'checkpoints'>[number]>,
  SameFields<BranchInfo, Result<'branches'>[number]>,
] = [true, true, true, true]

describe('the protocol the web client speaks (E3.2)', () => {
  it('[must not break: E3.2] knows the events every app sends, from the server\'s own description', () => {
    for (const name of ['command', 'history', 'chat', 'joined', 'left', 'ephemeral', 'cells', 'text']) expect(EVENT_NAMES.has(name)).toBe(true)
    expect(EVENT_NAMES.has('commands')).toBe(false)
  })

  it('hands its listeners only the events a server sends', () => {
    expect(isEventName('command')).toBe(true)
    expect(isEventName('commands')).toBe(false)
  })
})
