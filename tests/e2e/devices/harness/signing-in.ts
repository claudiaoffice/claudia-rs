// How every test signs in (E18.14): under a name and with a password, through a form of the web client or in a scripted
// window's hello. Tests never fill in a name or a password themselves, so that what signing in takes changes here alone.
import type { Locator, Page } from '@playwright/test'

/** Who signs in on every device: the one user a document has, who creates it, until others can be invited (Taiga #1214).
 *  Ana's and Ben's devices are two of hers. */
export const USER = 'Ana'
/** The password of every user of the tests: one the form takes. */
export const PASSWORD = 'Thesis-2027'

/** Fills in the form that creates or opens a document, on the front page or in a dialog: `document`, by the name typed,
 *  as `user`, with the password every user has unless a test types another. Not on a page that fills in the document itself,
 *  as one opened with `?doc=`, or in a browser that opened a document before: the two would write into one field at the same
 *  time (Taiga #1244), and `fillInUser` is enough there. */
export async function fillInDocumentForm(form: Page | Locator, document: string, user: string, password = PASSWORD): Promise<void> {
  await form.locator('input[name=document]').fill(document)
  await fillInUser(form, user, password)
}

/** Fills in who signs in, in the form whose document the page fills in by itself. Its buttons wait for that. */
export async function fillInUser(form: Page | Locator, user: string, password = PASSWORD): Promise<void> {
  await form.locator('input[name=user]').fill(user)
  await form.locator('input[name=password]').fill(password)
}

/** The parameters of protocol 4's hello of `user`: opens the document of the socket, or creates one. */
export function helloOf(user: string, create: boolean): Record<string, unknown> {
  return { protocol: 4, user, password: PASSWORD, create }
}
