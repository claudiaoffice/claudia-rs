// Properties of the text view (Taiga #1055), seeded (coding standards §2): a change is applied whole or not at all, and
// whatever the keys, others' changes and answers do in between, the window ends drawing the device's text, each
// character once.
import * as fc from 'fast-check'
import { describe, expect, it } from 'vitest'
import { reactive } from 'vue'
import type { CharId, TextEvent, TextParagraph } from '~/lib/protocol-4.generated'
import { isUnanswered } from '~/lib/protocol-4/drawn-text'
import { emptyPeople, type PeopleState } from '~/lib/protocol-4/people'
import { emptyTextView, TextView, type TextViewState } from '~/lib/protocol-4/text-view'
import type { DeviceLinkState } from '~/lib/protocol-4/device-link'
import { applyOperations, charactersOf, OutOfStep, paragraphsOf } from '~/lib/protocol-4/window-text'
import { WindowSocket } from '~/lib/protocol-4/window-socket'
import { ModelDevice } from './model-device'
import { HELLO, WELCOME, ScriptedSocket } from './scripted-device'
import { flush } from './manual-time'

const SEED = 1055
const RUNS = 150

const A = 'a000000000000001'
const START: TextParagraph[] = [
  { id: [A, 1], style: 'body', chunks: [{ series: A, start: 2, text: 'Hello', author: null, via: null }] },
  { id: [A, 7], style: 'body', chunks: [{ series: A, start: 8, text: 'world', author: null, via: null }] },
]

/** An id the start text holds (1–12), or one it does not (90–92). */
const someId = fc.oneof(fc.integer({ min: 1, max: 12 }), fc.integer({ min: 90, max: 92 })).map((n): CharId => [A, n])
const operation: fc.Arbitrary<TextEvent> = fc.oneof(
  fc.record({ op: fc.constant('insert' as const), after: someId, chunk: fc.record({ series: fc.constant('b'), start: fc.nat(50), text: fc.constantFrom('x', 'yz'), author: fc.constant(null), via: fc.constant(null) }) }),
  fc.record({ op: fc.constant('paragraph' as const), after: someId, paragraph: fc.nat(50).map((n): CharId => ['p', n]), style: fc.constant('body') }),
  fc.record({ op: fc.constant('delete' as const), char_ranges: fc.array(fc.record({ from: someId, to: someId }), { minLength: 1, maxLength: 2 }) }),
)

describe('a change of the window text', () => {
  it('is applied whole, operation by operation, or not at all', () => {
    fc.assert(
      fc.property(fc.array(operation, { maxLength: 4 }), (operations) => {
        const text = paragraphsOf(START)
        const before = JSON.stringify(text)
        let whole
        try {
          whole = applyOperations(text, operations)
        } catch (error) {
          expect(error).toBeInstanceOf(OutOfStep)
          expect(JSON.stringify(text)).toBe(before)
          return
        }
        const stepwise = operations.reduce((t, op) => applyOperations(t, [op]), paragraphsOf(START))
        expect(whole).toEqual(stepwise)
        expect(JSON.stringify(text)).toBe(before)
      }),
      { seed: SEED, numRuns: RUNS },
    )
  })
})

/** One thing that happens: a key, a click, someone else's change, or the device answering the next request. */
type Step =
  | { key: 'type'; text: string }
  | { key: 'enter' | 'backspace' | 'delete' }
  | { key: 'move'; direction: -1 | 1; extend: boolean }
  | { key: 'click'; at: number }
  | { others: 'insert'; at: number; ch: string }
  | { others: 'delete'; at: number }
  | { device: 'answer' }

const step: fc.Arbitrary<Step> = fc.oneof(
  { weight: 4, arbitrary: fc.record({ key: fc.constant('type' as const), text: fc.constantFrom('a', 'b', 'é', '\u{1F600}', 'cd') }) },
  { weight: 1, arbitrary: fc.record({ key: fc.constantFrom('enter' as const, 'backspace' as const, 'delete' as const) }) },
  { weight: 2, arbitrary: fc.record({ key: fc.constant('move' as const), direction: fc.constantFrom(-1 as const, 1 as const), extend: fc.boolean() }) },
  { weight: 1, arbitrary: fc.record({ key: fc.constant('click' as const), at: fc.nat(30) }) },
  { weight: 1, arbitrary: fc.record({ others: fc.constant('insert' as const), at: fc.nat(30), ch: fc.constantFrom('X', 'Y') }) },
  { weight: 1, arbitrary: fc.record({ others: fc.constant('delete' as const), at: fc.nat(30) }) },
  { weight: 4, arbitrary: fc.record({ device: fc.constant('answer' as const) }) },
)

type State = TextViewState & PeopleState & DeviceLinkState

/** A window on the model device: requests are answered one at a time, in order, when the test says so. */
class Harness {
  readonly socket = new ScriptedSocket()
  readonly device = new ModelDevice(' Hello world')
  readonly state: State = reactive({ ...emptyTextView(), ...emptyPeople(), status: 'open', error: '', fileLost: null })
  readonly view = new TextView(this.state)
  private answered = 1

  async open() {
    const window = new WindowSocket({ url: 'ws://device/api/docs/d/ws', hello: HELLO, socket: () => this.socket })
    const welcome = window.connect()
    this.socket.open()
    this.socket.answer(1, WELCOME)
    this.view.welcome(await welcome, window)
    await this.answerNext()
  }

  /** The device takes the next request the window sent, sends its events, then its answer. */
  async answerNext(): Promise<boolean> {
    const request = this.socket.sent.find((frame) => frame.id > this.answered)
    if (!request) return false
    this.answered = request.id
    if (request.method === 'replace_text') {
      const { operations, cursor } = this.device.replaceText(request.params as Parameters<ModelDevice['replaceText']>[0])
      if (operations.length) this.socket.push('text', { cause: request.id, operations })
      this.socket.answer(request.id, { version: 'v', waiting: false, cursor })
    } else if (request.method === 'paragraphs') {
      this.socket.answer(request.id, { version: 'v', styles: {}, lists: [], schemes: [], paragraphs: this.device.paragraphs() })
    } else this.socket.answer(request.id, {})
    await flush()
    return true
  }

  async run(s: Step) {
    if ('device' in s) await this.answerNext()
    else if ('others' in s) {
      const operations = s.others === 'insert' ? this.device.othersInsert(s.at, s.ch) : this.device.othersDelete(s.at)
      if (operations.length) this.socket.push('text', { operations })
    } else if (s.key === 'type') this.view.type(s.text)
    else if (s.key === 'enter') this.view.enter()
    else if (s.key === 'backspace') this.view.backspace()
    else if (s.key === 'delete') this.view.deleteForward()
    else if (s.key === 'move') this.move(s.direction, s.extend)
    else this.view.select(s.at, s.at)
    await flush()
  }

  private move(direction: -1 | 1, extend: boolean) {
    const at = this.state.caretAt + direction
    this.view.select(extend ? this.state.markAt : at, at)
  }

  drawn(): string {
    return this.state.paragraphs.map((p) => ' ' + p.characters.map((c) => c.ch).join('')).join('')
  }

  /** Every character id drawn, as text; unanswered characters have none. */
  ids(): string[] {
    return this.state.paragraphs.flatMap((p) => [p.id, ...p.characters.map((c) => c.id)]).flatMap((id) => (isUnanswered(id) ? [] : [`${id[0]}:${id[1]}`]))
  }
}

describe('the queue of edits not answered yet', () => {
  it('[must not break: E18.3] ends drawing the device’s text, each character once, whatever comes in between', async () => {
    await fc.assert(
      fc.asyncProperty(fc.array(step, { maxLength: 40 }), async (steps) => {
        const h = new Harness()
        await h.open()
        for (const s of steps) {
          await h.run(s)
          const ids = h.ids()
          expect(new Set(ids).size).toBe(ids.length) // nothing drawn twice
        }
        while (await h.answerNext()); // every request answered, in order
        expect(h.state.textReady).toBe(true)
        expect(h.drawn()).toBe(h.device.visible())
      }),
      { seed: SEED, numRuns: RUNS },
    )
  })

  it('draws what was typed at once, before any answer', async () => {
    await fc.assert(
      fc.asyncProperty(fc.array(fc.constantFrom('a', 'é', '\u{1F600}'), { minLength: 1, maxLength: 8 }), async (keys) => {
        const h = new Harness()
        await h.open()
        for (const key of keys) h.view.type(key)
        expect(h.drawn()).toBe(' Hello world' + keys.join(''))
        while (await h.answerNext());
        expect(h.drawn()).toBe(h.device.visible())
        expect(charactersOf(paragraphsOf(h.device.paragraphs())).length).toBe(h.ids().length)
      }),
      { seed: SEED, numRuns: 50 },
    )
  })
})
