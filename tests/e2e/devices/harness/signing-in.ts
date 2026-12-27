// How every test signs in (E18.14): under a name and with a password, through a form of the web client or in a scripted
// window's hello. Tests never fill in a name or a password themselves, so that what signing in takes changes here alone.
import type { Locator, Page } from '@playwright/test'

/** The password of every user of the tests: one the form takes. */
export const PASSWORD = 'Thesis-2027'

/** Fills in the form that creates or opens a document, on the front page or in a dialog: `document`, by the name typed,
 *  as `user`, with the password every user has unless a test types another. */
export async function fillInDocumentForm(form: Page | Locator, document: string, user: string, password = PASSWORD): Promise<void> {
  await form.locator('input[name=document]').fill(document)
  await form.locator('input[name=user]').fill(user)
  await form.locator('input[name=password]').fill(password)
}

/** The parameters of protocol 4's hello of `user`: opens the document of the socket, or creates one; with `code`, for the first
 *  time, choosing the password. */
export function helloOf(user: string, create: boolean, code?: string): Record<string, unknown> {
  return { protocol: 4, user, password: PASSWORD, create, ...(code === undefined ? {} : { one_time_code: code }) }
}
