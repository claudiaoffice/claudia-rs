// What the formula bar offers while a formula is typed: the names (and, after `Table[`, the columns) that fit what is
// typed, listed under it (E6.5, mock 5), and the signature and an example of the function the caret is inside of
// (E13.5).
import { computed, getCurrentScope, onScopeDispose, ref, watch, type Ref } from 'vue'
import { currentFunctionAt } from './formula-help'
import { applyCompletion, completionsAt, type Completion, type NameInfo } from './names'
import type { EditState } from './sheet-context'
import type { Session } from './session'

/** Tab takes the marked name, the arrows move the mark, Esc closes the list; Enter still ends the edit, so a formula
 * can always be finished without the list in the way. `taken` puts the caret where the name ends. */
export function useFormulaCompletion(edit: Ref<EditState | null>, names: () => NameInfo[], taken: (caret: number) => void) {
  const completion = computed(() => (edit.value ? completionsAt(edit.value.text, edit.value.caret, names(), edit.value.sheet) : null))
  const choice = ref(0)
  const closed = ref(false) // Esc closed the list for what is typed so far
  watch(completion, (now, before) => {
    choice.value = 0
    if (!now || now.from !== before?.from) closed.value = false
  })
  const completing = computed(() => (completion.value && !closed.value ? completion.value : null))

  function take(item?: Completion) {
    const found = completion.value
    const e = edit.value
    const picked = item ?? found?.items[choice.value]
    if (!found || !e || !picked) return
    const next = applyCompletion(e.text, e.caret, found, picked)
    e.text = next.text
    e.caret = next.caret
    taken(next.caret)
  }

  function onKey(event: KeyboardEvent) {
    const open = completing.value
    if (!open) return
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      choice.value = (choice.value + (event.key === 'ArrowDown' ? 1 : open.items.length - 1)) % open.items.length
    } else if (event.key === 'Tab' && !event.shiftKey) {
      take()
    } else if (event.key === 'Escape') {
      closed.value = true
    } else {
      return
    }
    event.preventDefault()
    event.stopPropagation()
  }

  // the list's keys come before the formula bar's and the grid's while it is open
  const listen = typeof window !== 'undefined'
  watch(completing, (now) => {
    if (!listen) return
    if (now) window.addEventListener('keydown', onKey, true)
    else window.removeEventListener('keydown', onKey, true)
  })
  if (getCurrentScope()) onScopeDispose(() => listen && window.removeEventListener('keydown', onKey, true))

  return { completing, choice, take, onKey }
}

/** The help of the function the caret is inside of, as the server has it; `example` is its first worked example (after
 * the blank line that ends the description), empty for a core function, which has none. */
export function useFormulaHelp(edit: Ref<EditState | null>, session: Pick<Session, 'functionHelp'>) {
  const name = computed(() => (edit.value ? currentFunctionAt(edit.value.text, edit.value.caret) : null))
  const help = ref<{ signature: string; help: string } | null>(null)
  watch(name, async (now) => {
    if (!now) {
      help.value = null
      return
    }
    const found = await session.functionHelp(now)
    if (name.value !== now) return // the caret moved again before the server answered
    help.value = found === false ? null : found
  })
  const example = computed(() => help.value?.help.split('\n\n')[1]?.split('\n')[0] ?? '')
  return { help, example }
}
