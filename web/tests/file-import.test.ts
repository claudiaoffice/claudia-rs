import { describe, expect, it } from 'vitest'
import { computed, ref } from 'vue'
import { useFileImport } from '~/lib/file-import'
import type { Upload, Uploaded } from '~/lib/open'

const HERE = 'http://127.0.0.1:8765'

function file(name: string, size = 10) {
  return { name, size } as File
}

const sheet: Uploaded = { upload: 'u1', name: 'budget.xlsx', format: 'xlsx', app: 'computes', size: 10, hosted: true, suggested_id: 'budget' }

/** An upload that answers when the test says so. */
function pending() {
  let answer: (value: Awaited<Upload['done']>) => void = () => {}
  let aborted = false
  const upload: Upload = {
    done: new Promise((resolve) => (answer = resolve)),
    abort: () => {
      aborted = true
      answer({ cancelled: true })
    },
  }
  return { upload, answer: (value: Awaited<Upload['done']>) => answer(value), aborted: () => aborted }
}

function make(windowApp: string | null = null, answer: Awaited<Upload['done']> = sheet) {
  const sent: string[] = []
  const progress: Array<(fraction: number) => void> = []
  const imports = useFileImport({
    origin: computed(() => HERE),
    windowApp: ref(windowApp),
    send: (origin, f, onProgress) => {
      sent.push(`${origin} ${f.name}`)
      progress.push(onProgress)
      return { done: Promise.resolve(answer), abort: () => {} }
    },
    place: async () => ({ app: 'computes', id: 'budget' }),
  })
  return { imports, sent, progress }
}

describe('a file from the computer', () => {
  it('shows what its name tells at once, then what the server says once it is there', async () => {
    const { imports, sent } = make()
    const taking = imports.take(file('budget.xlsx'))
    expect(imports.incoming.value).toMatchObject({ name: 'budget.xlsx', format: 'xlsx', app: 'computes', suggested_id: 'budget' })
    expect(imports.phase.value).toBe('sending')
    await taking
    expect(sent).toEqual([`${HERE} budget.xlsx`])
    expect(imports.incoming.value).toEqual(sheet)
    expect(imports.phase.value).toBe('sent')
    expect(imports.sent.value).toBe(1)
  })
  it('says what went wrong while sending', async () => {
    const { imports } = make(null, { error: 'Too large.' })
    await imports.take(file('budget.xlsx'))
    expect(imports.error.value).toBe('Too large.')
  })
  it('is refused by a desktop window of another app, by its name or by what the server found', async () => {
    const byName = make('composes')
    await byName.imports.take(file('budget.xlsx'))
    expect(byName.imports.incoming.value).toBeNull()
    expect(byName.imports.refusal.value).toBe('This is a table. Open it with Claudia Computes.')
    const byContents = make('composes')
    await byContents.imports.take(file('budget.claudia'))
    expect(byContents.imports.incoming.value).toBeNull()
    expect(byContents.imports.refusal.value).toBe('This is a table. Open it with Claudia Computes.')
  })
  it('stops sending and forgets the file on Cancel', async () => {
    const upload = pending()
    const imports = useFileImport({ origin: computed(() => HERE), windowApp: ref(null), send: () => upload.upload, place: async () => ({ error: '' }) })
    const taking = imports.take(file('budget.xlsx'))
    imports.cancel()
    await taking
    expect(upload.aborted()).toBe(true)
    expect(imports.incoming.value).toBeNull()
  })
  it('becomes a document: reading, then opening, and is gone once it is open', async () => {
    const { imports } = make()
    await imports.take(file('budget.xlsx'))
    const phases: string[] = []
    await imports.importAs(async (given, onAnswered) => {
      expect(given).toEqual(sheet)
      phases.push(imports.phase.value)
      onAnswered()
      phases.push(imports.phase.value)
      return ''
    })
    expect(phases).toEqual(['reading', 'opening'])
    expect(imports.incoming.value).toBeNull()
  })
  it('stays to be opened again when it could not become a document', async () => {
    const { imports } = make()
    await imports.take(file('budget.xlsx'))
    await imports.importAs(async () => 'That name is taken.')
    expect(imports.error.value).toBe('That name is taken.')
    expect(imports.phase.value).toBe('sent')
    expect(imports.incoming.value).toEqual(sheet)
  })
  it('places a Claudia file as it is and says which document it became', async () => {
    const { imports } = make()
    await imports.take(file('budget.claudia'))
    expect(await imports.placeIncoming()).toEqual({ app: 'computes', id: 'budget' })
    expect(imports.incoming.value).toBeNull()
  })
  it('stays when the server could not place it', async () => {
    const imports = useFileImport({ origin: computed(() => HERE), windowApp: ref(null), send: () => ({ done: Promise.resolve(sheet), abort: () => {} }), place: async () => ({ error: 'Broken file.' }) })
    await imports.take(file('budget.claudia'))
    expect(await imports.placeIncoming()).toBeNull()
    expect(imports.error.value).toBe('Broken file.')
    expect(imports.phase.value).toBe('sent')
  })
  it('opens the document a file already is, instead of importing it again', async () => {
    const { imports } = make(null, { ...sheet, same_document: 'budget-2027' })
    await imports.take(file('budget.claudia'))
    expect(imports.existing()).toEqual({ id: 'budget-2027', app: 'computes' })
    expect(imports.incoming.value).toBeNull()
  })
  it('lights the page up for a file dragged over it, and for nothing else', () => {
    const { imports } = make()
    imports.dragOver({ dataTransfer: { types: ['text/plain'] } } as unknown as DragEvent)
    expect(imports.dragging.value).toBe(false)
    imports.dragOver({ dataTransfer: { types: ['Files'] } } as unknown as DragEvent)
    expect(imports.dragging.value).toBe(true)
  })
  it('says what the picker takes: the window’s own app, or every app', () => {
    expect(make('composes').imports.takes.value).toBe('Word, OpenDocument or Claudia texts, or drop one anywhere on this page.')
    expect(make().imports.takes.value).toBe('Word, Excel, PowerPoint, OpenDocument or Claudia, or drop one anywhere on this page.')
  })
})
