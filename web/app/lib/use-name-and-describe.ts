// The state behind the Name & describe… dialog (D1317), one for the three apps: what the server says about the thing
// when the dialog opens, the names in use (to refuse a taken one as she types), and the one request that saves name and
// description together. A name the server refuses keeps the dialog open with her entry and the server's sentence. The
// dialog itself is `NameAndDescribeDialog.vue`; `done` is where the caller puts the focus back.

import { ref } from 'vue'
import { isRefused, nameAndDescribeParams, unnamedRangeDetails, type NameAndDescribeForm, type Refused, type TakenNames, type ThingDetails } from './name-and-describe'
import type { NameRegion } from './names'

/** What the dialog needs of a session; computes adds the request for cells that have no name yet. */
export interface NameAndDescribeHost {
  thingDetails(id: string): Promise<ThingDetails | false>
  nameAndDescribe(params: { id: string; name: string; description: string; decorative: boolean }): Promise<boolean | Refused>
  nameAndDescribeRange?(range: NameRegion, name: string, description: string): Promise<string | false | Refused>
  namesInUse?(): TakenNames
}

/** The name the server refused and its sentence: shown while the name field still says that name. */
export interface NameRefusal {
  name: string
  sentence: string
}

export function useNameAndDescribe(session: NameAndDescribeHost, done: () => void = () => undefined) {
  const details = ref<ThingDetails | null>(null)
  const taken = ref<TakenNames>(new Map())
  const refused = ref<NameRefusal | null>(null)
  let region: NameRegion | null = null
  let saving = false

  function show(found: ThingDetails): void {
    taken.value = session.namesInUse?.() ?? new Map()
    refused.value = null
    details.value = found
  }
  /** Open for a thing that has an id; stays shut (the reason has been shown) when the server does not know it. */
  async function open(id: string): Promise<void> {
    region = null
    const found = await session.thingDetails(id)
    if (found) show(found)
  }
  /** Open for cells that have no name: the name is required, and they become a thing when it is saved. */
  function openRange(range: NameRegion): void {
    region = range
    show(unnamedRangeDetails())
  }
  function send(current: ThingDetails, form: NameAndDescribeForm): Promise<unknown> {
    if (region && session.nameAndDescribeRange) return session.nameAndDescribeRange(region, form.name.trim(), form.decorative ? '' : form.description.trim())
    return session.nameAndDescribe(nameAndDescribeParams(current.id, form))
  }
  /** Save; a name the server refuses keeps the dialog open with her entry and the reason (UX of D1304). */
  async function save(form: NameAndDescribeForm): Promise<void> {
    const current = details.value
    if (!current || saving) return
    saving = true
    try {
      const answer = await send(current, form)
      if (isRefused(answer)) {
        refused.value = { name: form.name, sentence: answer.refused }
        return
      }
    } finally {
      saving = false
    }
    close()
  }
  function close(): void {
    details.value = null
    refused.value = null
    region = null
    done()
  }
  return { details, taken, refused, open, openRange, save, close }
}
