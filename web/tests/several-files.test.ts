// A document with several files (Taiga #1212, D3229): when it is asked about, what goes to the device, and what the dialog says.
import { readFileSync } from 'node:fs'
import { describe, expect, it, vi } from 'vitest'
import { createSSRApp, ref } from 'vue'
import { renderToString } from 'vue/server-renderer'
import SeveralFilesDialog from '~/components/start/SeveralFilesDialog.vue'
import { fileWords, goOnWith, refusalWords, severalFiles, useSeveralFiles, type DocumentFile, type SeveralFiles } from '~/lib/several-files'

const NOW = Date.UTC(2026, 11, 24, 12)
const file = (name: string, minutesAgo: number | null, in_use = false): DocumentFile => ({ name, modified: minutesAgo === null ? null : NOW / 1000 - minutesAgo * 60, in_use })
const asked = (...files: DocumentFile[]): SeveralFiles => ({ folder: 'Documents/Claudia', set_aside: 'Set aside', files })
const TWO = asked(file('Thesis.claudia', 5, true), file('Thesis copy.claudia', 120))

/** A device that answers each request with the next of `answers`: a status and what it says; `null` when it is out of reach. */
function device(...answers: ([number, unknown?] | null)[]) {
  return vi.fn<typeof fetch>(async () => {
    const next = answers.shift()
    if (!next) throw new TypeError('offline')
    const [status, said] = next
    return new Response(said === undefined ? null : JSON.stringify(said), { status })
  })
}
/** What the `n`th request to `fetchImpl` sent. */
const sent = (fetchImpl: ReturnType<typeof device>, n: number) => JSON.parse(String(fetchImpl.mock.calls[n]?.[1]?.body)) as unknown

describe('asking the device for the files of a document', () => {
  it('is a question only when there are several', async () => {
    expect(await severalFiles('http://d', 'a-1', device([200, TWO]))).toEqual(TWO)
    expect(await severalFiles('http://d', 'a-1', device([200, asked(file('Thesis.claudia', 5, true))]))).toBeNull()
  })

  it('is none when the device does not say, so that opening the document says why', async () => {
    for (const answer of [[404], [500, { error: 'folder_unreadable' }], [200, null], [200, { files: 'x' }], null] as const) {
      expect(await severalFiles('http://d', 'a-1', device(answer as [number, unknown?] | null))).toBeNull()
    }
  })
})

describe('going on with one file', () => {
  it('[must not break: E18.13] sets aside only the files the person was told of', async () => {
    const fetchImpl = device([204])
    expect(await goOnWith('http://d', 'a-1', 'Thesis copy.claudia', TWO, fetchImpl)).toBeNull()
    expect(fetchImpl.mock.calls[0]?.[0]).toBe('http://d/api/docs/a-1/files')
    expect(sent(fetchImpl, 0)).toEqual({ open: 'Thesis copy.claudia', set_aside: ['Thesis.claudia'] })
  })

  it('says why not, in words', async () => {
    for (const why of ['changed', 'open_in_a_window', 'cannot_be_opened', 'cannot_be_set_aside'] as const) {
      expect(await goOnWith('http://d', 'a-1', 'x', TWO, device([409, { error: why }]))).toBe(why)
    }
    expect(await goOnWith('http://d', 'a-1', 'x', TWO, device([500, { error: 'new' }]))).toBe('cannot_be_opened')
    expect(await goOnWith('http://d', 'a-1', 'x', TWO, device(null))).toBe('unreachable')
    const words = (why: Parameters<typeof refusalWords>[0]) => refusalWords(why, 'Thesis', 'Copy.claudia', 'Set aside')
    expect(words('open_in_a_window')).toBe('“Thesis” is open in a window. Close it there first, to go on with another file.')
    expect(words('cannot_be_opened')).toBe('Copy.claudia cannot be opened. No file was moved. Choose another one.')
    expect(words('cannot_be_set_aside')).toContain('“Set aside”')
    expect(words('unreachable')).toBe('The server cannot be reached.')
  })
})

describe('the question before a document opens', () => {
  const asking = (fetchImpl: typeof fetch, open = vi.fn(async () => {})) => ({ open, several: useSeveralFiles({ origin: ref('http://d'), open, fetchImpl }) })

  it('opens the document once a file was chosen', async () => {
    const { several, open } = asking(device([200, TWO], [204]))
    expect(await several.asks('a-1', 'Thesis')).toBe(true)
    expect(several.question.value).toEqual({ id: 'a-1', name: 'Thesis', asked: TWO })
    await several.goOn('Thesis.claudia')
    expect(open).toHaveBeenCalledOnce()
    expect(several.question.value).toBeNull()
  })

  it('stays, and says why, when the file does not open', async () => {
    const { several, open } = asking(device([200, TWO], [409, { error: 'cannot_be_opened' }]))
    await several.asks('a-1', 'Thesis')
    await several.goOn('Thesis copy.claudia')
    expect(open).not.toHaveBeenCalled()
    expect(several.question.value?.asked).toEqual(TWO)
    expect(several.error.value).toContain('Thesis copy.claudia cannot be opened')
    expect(several.busy.value).toBe(false)
  })

  it('is asked again when the files changed, and not when one is left', async () => {
    const three = asked(...TWO.files, file('Third.claudia', 1))
    const more = asking(device([200, TWO], [409, { error: 'changed' }], [200, three]))
    await more.several.asks('a-1', 'Thesis')
    await more.several.goOn('Thesis.claudia')
    expect(more.several.question.value?.asked).toEqual(three)
    expect(more.several.error.value).toContain('have just changed')
    expect(more.open).not.toHaveBeenCalled()

    const one = asking(device([200, TWO], [409, { error: 'changed' }], [200, asked(file('Thesis.claudia', 5, true))]))
    await one.several.asks('a-1', 'Thesis')
    await one.several.goOn('Thesis.claudia')
    expect(one.several.question.value).toBeNull()
    expect(one.open).toHaveBeenCalledOnce()
  })

  it('opens nothing when it was cancelled, also while the device answers', async () => {
    const { several, open } = asking(device([200, TWO], [204]))
    await several.asks('a-1', 'Thesis')
    const going = several.goOn('Thesis.claudia')
    several.cancel()
    await going
    await several.goOn('Thesis.claudia')
    expect(open).not.toHaveBeenCalled()
    expect(await several.asks('a-1', 'Thesis')).toBe(false)
  })
})

describe('the dialog', () => {
  const render = (question: SeveralFiles, error = '') => renderToString(createSSRApp(SeveralFilesDialog, { name: 'Thesis', asked: question, busy: false, error }))

  it('names a file by its name, whether it is in use and when somebody last wrote in it', () => {
    expect(fileWords(file('A.claudia', 5, true), NOW)).toBe('A.claudia · in use, changed 5 min ago')
    expect(fileWords(file('A.claudia', 120), NOW)).toBe('A.claudia · changed 2 h ago')
    expect(fileWords(file('A.claudia', null), NOW)).toBe('A.claudia')
    expect(fileWords(file('A.claudia', null, true), NOW)).toBe('A.claudia · in use')
    // A step's time is whatever the device that made it said.
    expect(fileWords({ name: 'A.claudia', modified: 1e15, in_use: false }, NOW)).toBe('A.claudia')
  })

  it('has the file in use chosen, so that Open works at once', async () => {
    const html = await render(TWO, 'why not')
    expect(html).toContain('“Thesis” has 2 files')
    expect(html).toContain('Merge both into one')
    expect(html).toMatch(/<option value="Thesis.claudia"[^>]* selected/)
    expect(html).toMatch(/<button class="btn primary" type="submit"[^>]*>Open/)
    expect(html).not.toMatch(/type="submit" disabled/)
    expect(html).toMatch(/role="alert"[^>]*>why not</)
  })

  it('has none chosen when claudia has used none of ten, and waits for a choice', async () => {
    const html = await render(asked(...Array.from({ length: 10 }, (_, n) => file(`Copy ${n}.claudia`, n))))
    expect(html).toContain('Merge all 10 into one')
    expect(html).toContain('The other 9 files are moved to the folder “Set aside” in Documents/Claudia. Nothing is deleted.')
    expect(html).toMatch(/<option value="" disabled[^>]* selected/)
    expect(html).toMatch(/type="submit" disabled/)
  })

  it('is translated', () => {
    const words = [...['app/components/start/SeveralFilesDialog.vue', 'app/lib/several-files.ts'].map((path) => readFileSync(path, 'utf8')).join('\n').matchAll(/\bt\('([^']+)'/g)].map((found) => found[1] ?? '')
    const german = JSON.parse(readFileSync('public/i18n/de.json', 'utf8')) as Record<string, string>
    expect(words.length).toBeGreaterThan(15)
    expect(words.filter((each) => !german[each])).toEqual([])
  })
})
