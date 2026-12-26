// The file of an open document was deleted or replaced (Taiga #1213, D3230): the words for it, and whether the file that is
// there now opens as the same document.
import { translate as t } from './i18n'
import { filesOf } from './several-files'

/** What became of the file of an open document: deleted or moved out of the working folder, or another is in its place. */
export type FileLost = 'gone' | 'replaced'

/** What the window says of the lost file of the document called `name`. */
export function lostFileWords(why: FileLost, name: string): { title: string; says: string[] } {
  if (why === 'gone') {
    return {
      title: t('The file of “{name}” is gone', { name }),
      says: [
        t('It was deleted or moved to another folder, so you can’t type any further.'),
        t('To go on, put the file back where it was and open “{name}” again. If you no longer have it, copy the text from here.', { name }),
      ],
    }
  }
  return {
    title: t('The file of “{name}” was replaced', { name }),
    says: [
      t('Another file was put in its place, so you can’t type any further. claudia has not changed that file.'),
      t('What you wrote may be missing in it. You can copy the text from here.'),
    ],
  }
}

/** Whether `doc` can be opened from the file that is there now: not when that is another document's, and not when the person
 *  would first have to choose among several (D3229). No, too, when the device does not say. */
export async function newFileOpens(origin: string, doc: string, fetchImpl?: typeof fetch): Promise<boolean> {
  const known = await filesOf(origin, doc, fetchImpl)
  return known?.files.some((file) => file.in_use) ?? false
}
