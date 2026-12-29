// How a test makes Ben a user of Ana's document (E18.14, Taiga #1214), where inviting itself is not what it tests: Ana's device
// makes his one-time code, and his device comes in with it, over protocol 4 as their windows do. And the Share window, for the
// tests that invite in it.
import { expect, type Locator, type Page } from '@playwright/test'
import { Refusal, ScriptedWindow, type WindowOwner } from './scripted-window.js'

/** How long a person and their code may take to be known on every device. */
const KNOWN_MS = 30_000

/** Ana's device invites `person` to `doc`, who may edit unless `role` says otherwise: their one-time code. */
export async function inviteTo(ana: WindowOwner, doc: string, person: string, role: 'editor' | 'viewer' = 'editor'): Promise<string> {
  const window = await ScriptedWindow.open(ana, doc, `${ana.author}'s window, inviting`)
  try {
    return ((await window.request('add_user', { user: person, role })) as { code: string }).code
  } finally {
    window.close()
  }
}

/** The Share window of the document in `page`, opened from the menu. */
export async function openShare(page: Page): Promise<Locator> {
  await page.getByRole('menuitem', { name: 'File', exact: true }).click()
  await page.getByRole('menuitem', { name: 'Manage' }).click()
  await page.getByRole('menuitem', { name: /^Share/ }).click()
  return page.getByRole('dialog', { name: 'Share this document' })
}

/** The person of `device` comes in to `doc` with `code`, as soon as their device has heard of it. */
export async function comeIn(device: WindowOwner, doc: string, code: string): Promise<void> {
  const until = Date.now() + KNOWN_MS
  for (;;) {
    try {
      ;(await ScriptedWindow.open(device, doc, `${device.author}'s first window`, { one_time_code: code })).close()
      return
    } catch (error) {
      const notThereYet = error instanceof Refusal && ['code_wrong', 'restarted', 'not_found'].includes(error.code)
      if (!notThereYet || Date.now() > until) throw error
      await new Promise((later) => setTimeout(later, 50))
    }
  }
}

/** Waits until every one of `devices` has the person of each as a user of `doc`, confirmed: what each writes counts everywhere. */
export async function allAreUsers(devices: WindowOwner[], doc: string): Promise<void> {
  const people = devices.map((device) => device.author).sort()
  for (const device of devices) {
    const window = await ScriptedWindow.open(device, doc, `${device.author}'s window, reading the list`)
    const users = async () => {
      const list = (await window.request('roster')) as { user: string; state: string }[]
      return list.filter((person) => person.state === 'user').map((person) => person.user).sort()
    }
    await expect.poll(users, { message: `the users on ${device.author}'s device`, timeout: KNOWN_MS }).toEqual(expect.arrayContaining(people))
    window.close()
  }
}
