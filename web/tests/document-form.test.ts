// The form of the front page (E18.14, split from `OpenDialog.vue`): what it takes for the document meant, what it says when
// something is missing or wrong, and what it asks the device for. And what the page changes of a listed document.
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { nextTick, ref } from 'vue'
import type { AnySession, Listed } from '~/lib/open'

vi.stubGlobal('location', { search: '', protocol: 'http:', host: 'd', hostname: 'd' })
const openOnDevice = vi.hoisted(() => vi.fn())
const openSession = vi.hoisted(() => vi.fn())
const saveDetails = vi.hoisted(() => vi.fn())
const deleteFromServer = vi.hoisted(() => vi.fn())
const fetchTemplates = vi.hoisted(() => vi.fn())
const startFromTemplate = vi.hoisted(() => vi.fn())
vi.mock('~/lib/protocol-4/opening', () => ({ openOnDevice }))
vi.mock('~/lib/open', async (actual) => ({ ...(await actual<object>()), openSession, saveDetails, deleteFromServer }))
vi.mock('~/lib/templates', async (actual) => ({ ...(await actual<object>()), fetchTemplates, startFromTemplate }))
const { useDocumentForm } = await import('~/lib/document-form')
const { useListedDocumentChanges } = await import('~/lib/listed-document-changes')

const listed = (id: string, name: string, app = 'composes') => ({ id, name, app }) as Listed
const THESIS = listed('a-1', 'Thesis')

/** The form on a device that lists `documents`, filled in as Ana with "Thesis". */
function formOn(documents: Listed[] = [THESIS], more: { windowApp?: string; onDevice?: boolean; asks?: boolean; older?: string[] } = {}) {
  const opened = vi.fn<(session: AnySession) => void>()
  const keepOpened = vi.fn<(app: string, id: string) => void>()
  const asksWhichFile = vi.fn(async () => more.asks ?? false)
  const form = useDocumentForm({
    server: ref('d'),
    origin: ref('http://d'),
    windowApp: ref(more.windowApp ?? null),
    documents: ref(documents),
    madeByOlderVersion: ref(more.older ?? []),
    listed: async () => {},
    onDevice: () => more.onDevice ?? true,
    asksWhichFile,
    keepOpened,
    opened,
  })
  form.doc.value = 'Thesis'
  form.user.value = ' Ana '
  form.password.value = 'Thesis-2027'
  form.newApp.value = 'composes'
  return { form, opened, keepOpened, asksWhichFile }
}

beforeEach(() => {
  vi.resetAllMocks()
  openOnDevice.mockResolvedValue({ state: { doc: 'a-1', app: 'composes' } })
})

describe('the document meant', () => {
  it('is the one whose name was typed, or the one chosen from the list', async () => {
    const { form } = formOn([THESIS, listed('b-1', 'Letter'), listed('c-1', 'Letter', 'creates')])
    expect(form.meantId.value).toBe('a-1')
    form.startingNew.value = true
    form.choose('c-1', 'creates')
    await nextTick()
    expect([form.doc.value, form.meantId.value, form.docApp.value, form.startingNew.value]).toEqual(['Letter', 'c-1', 'creates', false])
    form.doc.value = 'Thesis'
    await nextTick()
    expect([form.meantId.value, form.docApp.value]).toEqual(['a-1', 'composes'])
  })

  it('is of the app of its window when no document has the name', async () => {
    const { form } = formOn([], { windowApp: 'creates' })
    form.doc.value = 'New slides'
    await nextTick()
    expect(form.docApp.value).toBe('creates')
  })
})

describe('signing in', () => {
  it('[must not break: E18.14] sends what was typed to the device, for the document meant', async () => {
    const { form, opened, keepOpened } = formOn()
    await form.go('open')
    expect(openOnDevice).toHaveBeenCalledWith(expect.objectContaining({ doc: 'a-1', name: undefined, user: 'Ana', password: 'Thesis-2027', create: false }))
    expect(opened).toHaveBeenCalledWith({ state: { doc: 'a-1', app: 'composes' } })
    expect(keepOpened, 'for “opened before”').toHaveBeenCalledExactlyOnceWith('composes', 'a-1')
    await form.create()
    expect(openOnDevice).toHaveBeenLastCalledWith(expect.objectContaining({ doc: 'new', name: 'Thesis', create: true }))
    expect(form.busy.value).toBe(false)
  })

  it('asks for what is missing before it asks the device', async () => {
    const { form } = formOn()
    form.password.value = ''
    await form.go('open')
    expect(form.error.value).toBe('Fill in the document, your name and your password.')
    form.password.value = 'Thesis-2027'
    await form.go('recover')
    expect(form.error.value).toBe('Fill in the document, your name, the recovery key and a new password.')
    form.newApp.value = ''
    await form.go('create')
    expect(form.error.value).toBe('Choose Table, Text or Slides first.')
    expect(openOnDevice).not.toHaveBeenCalled()
  })

  it('says which document a name means when several have it', async () => {
    const { form } = formOn([THESIS, listed('b-1', 'Thesis')])
    await form.go('open')
    expect(form.error.value).toContain('More than one document is called “Thesis”')
  })

  it('opens nothing while the person is asked which file to go on with', async () => {
    const { form, asksWhichFile } = formOn([THESIS], { asks: true })
    await form.go('open')
    expect(asksWhichFile).toHaveBeenCalledWith('a-1', 'Thesis')
    expect(openOnDevice).not.toHaveBeenCalled()
    expect(form.busy.value).toBe(false)
  })

  it('says why it was refused', async () => {
    const { form } = formOn()
    const refusedWith = async (how: 'open' | 'create', failure: unknown) => {
      openOnDevice.mockRejectedValueOnce(failure)
      await form.go(how)
      return form.error.value
    }
    expect(await refusedWith('open', { code: 'unauthorized' })).toBe('The name or password is not right.')
    expect(await refusedWith('open', { code: 'held', message: 'An older version made it.' })).toBe('An older version made it.')
    expect(await refusedWith('open', null)).toBe('Could not connect.')
  })

  it('waits after too many tries, and does not ask the device meanwhile', async () => {
    vi.useFakeTimers()
    const { form } = formOn()
    openOnDevice.mockRejectedValueOnce({ code: 'too_many_tries', retryAfter: 2 })
    await form.go('open')
    expect([form.error.value, form.wait.waiting.value]).toEqual(['', true])
    await form.go('open')
    expect(openOnDevice).toHaveBeenCalledOnce()
    vi.advanceTimersByTime(2000)
    await form.go('open')
    expect(openOnDevice).toHaveBeenCalledTimes(2)
    form.wait.clear()
    vi.useRealTimers()
  })
})

describe('what still goes to a server of protocol 3', () => {
  const session = (justCreated = false) => ({ state: { app: 'composes', doc: '' }, justCreated, newRecoveryKey: async () => 'ABCD', close: vi.fn() })

  it('comes back in with the recovery key', async () => {
    const { form, opened, keepOpened } = formOn()
    const back = session()
    openSession.mockResolvedValue(back)
    form.recoveryKey.value = 'WXYZ'
    await form.go('recover')
    expect(form.recoveryKey.value).toBe('')
    expect(keepOpened).toHaveBeenCalledWith('composes', 'Thesis')
    expect(opened).toHaveBeenCalledWith(back)
    openSession.mockRejectedValueOnce({ code: 'unauthorized' })
    form.recoveryKey.value = 'WXYZ'
    await form.go('recover')
    expect(form.error.value).toBe('That recovery key does not fit this document.')
  })

  it('shows the recovery key of a new document before the person goes in', async () => {
    const { form, opened } = formOn()
    const made = session(true)
    openSession.mockResolvedValue(made)
    await form.go('create', 'token')
    expect(opened).not.toHaveBeenCalled()
    expect(form.fresh.value?.key).toBe('ABCD')
    form.proceed()
    expect(opened).toHaveBeenCalledWith(made)
  })

  it('asks which template a new presentation starts from, when there are several', async () => {
    const { form } = formOn()
    form.newApp.value = 'creates'
    const templates = [{ id: 'claudia', builtin: true }, { id: 'ours', builtin: false }]
    fetchTemplates.mockResolvedValue({ templates })
    await form.create()
    expect(form.templateChoice.value).toHaveLength(2)
    startFromTemplate.mockResolvedValueOnce({ error: 'No such template.' })
    await form.createFromTemplate('ours')
    expect(form.templateError.value).toBe('No such template.')
    startFromTemplate.mockResolvedValueOnce({ upload: 'token' })
    openSession.mockResolvedValue(session())
    await form.createFromTemplate('ours')
    expect(form.templateChoice.value).toBeNull()
  })
})

describe('a document made of a file', () => {
  const fields = { name: ' Report ', user: ' Ana ', password: 'Thesis-2027' }

  it('is asked for by the file’s token, shown once it is there, and leaves the form as it was', async () => {
    const { form, opened } = formOn()
    expect(await form.importDocument('token', fields)).toBe('made')
    expect(openOnDevice).toHaveBeenCalledWith(expect.objectContaining({ doc: 'new', create: true, name: 'Report', import: 'token', user: 'Ana', password: 'Thesis-2027' }))
    expect(opened).toHaveBeenCalledOnce()
    expect(form.doc.value).toBe('Thesis')
  })

  it('says why it was not made, and what the reason is about', async () => {
    const { form, opened } = formOn()
    const refusedWith = async (failure: unknown, more = {}) => {
      openOnDevice.mockRejectedValueOnce(failure)
      return form.importDocument('token', { ...fields, ...more })
    }
    expect(await refusedWith({ code: 'import_gone' })).toBe('import_gone')
    expect(await refusedWith({ code: 'weak_password' })).toEqual({ words: 'Choose a password of at least 8 characters, with a capital letter, a small letter and a digit.', ofPassword: true })
    expect(await refusedWith({ code: 'closed', message: 'code 1006' })).toEqual({ words: 'The connection to your device was lost.', ofPassword: false })
    expect(await refusedWith({ code: 'internal', message: 'The document could not be saved.' })).toEqual({ words: 'The document could not be saved.', ofPassword: false })
    expect(await refusedWith({})).toEqual({ words: 'Could not connect.', ofPassword: false })
    expect(opened).not.toHaveBeenCalled()
  })

  it('asks for what is missing before it asks the device', async () => {
    const { form } = formOn()
    expect(await form.importDocument('token', { ...fields, name: '  ' })).toEqual({ words: 'Fill in the document, your name and your password.', ofPassword: false })
    expect(openOnDevice).not.toHaveBeenCalled()
  })
})

describe('changing a listed document', () => {
  function changesOf(documents = ref([THESIS, listed('b-1', 'Letter')])) {
    const [user, notice, forget] = [ref(''), ref(''), vi.fn<(app: string, id: string) => void>()]
    return { changes: useListedDocumentChanges({ server: ref('d'), documents, user, notice, forget }), documents, user, notice, forget }
  }
  const ana = { user: 'Ana', password: 'Thesis-2027' }

  it('saves its description and tags, or says why not', async () => {
    const { changes, documents, user, notice } = changesOf()
    changes.editDetails('a-1', 'composes')
    saveDetails.mockResolvedValueOnce({ error: 'Not right.' })
    await changes.saveEditing({ ...ana, description: 'Mine', tags: ['uni'] })
    expect([changes.detailsError.value, changes.editing.value?.id]).toEqual(['Not right.', 'a-1'])
    saveDetails.mockResolvedValueOnce({ description: 'Mine', tags: ['uni'] })
    await changes.saveEditing({ ...ana, description: 'Mine', tags: ['uni'] })
    expect(documents.value[0]).toMatchObject({ id: 'a-1', description: 'Mine', tags: ['uni'] })
    expect([changes.editing.value, user.value]).toEqual([null, 'Ana'])
    expect(notice.value).toBe('The description and tags of a-1 are saved.')
  })

  it('deletes it, or says why not, and nothing without a question', async () => {
    const { changes, documents, notice, forget } = changesOf()
    await changes.deleteListed(ana)
    expect(deleteFromServer).not.toHaveBeenCalled()
    changes.askDelete(THESIS)
    deleteFromServer.mockResolvedValueOnce({ error: 'Only an owner.' })
    await changes.deleteListed(ana)
    expect(changes.deleteError.value).toBe('Only an owner.')
    deleteFromServer.mockResolvedValueOnce({ deleted: true })
    await changes.deleteListed(ana)
    expect(documents.value.map((d) => d.id)).toEqual(['b-1'])
    expect(forget).toHaveBeenCalledWith('composes', 'a-1')
    expect(notice.value).toBe('a-1 is deleted from the server.')
  })
})

describe('who is not let in', () => {
  /** What the form says once the device refused with `code`. */
  async function said(code: string, more: object = {}, how: 'open' | 'create' = 'open') {
    openOnDevice.mockRejectedValue(Object.assign(new Error('in the device’s words'), { code, ...more }))
    const { form, opened } = formOn()
    await form.go(how)
    expect(opened).not.toHaveBeenCalled()
    return form.error.value
  }

  it('is told that the name or the password is not right, never which', async () => {
    expect(await said('unauthorized')).toBe('The name or password is not right.')
  })

  it('is told who has opened the document on this computer', async () => {
    expect(await said('signed_in_as_another', { signedIn: 'Ben' })).toBe('Ben has opened “Thesis” on this computer. To open it as someone else, start claudia again.')
  })

  it('is told what a password needs, and that an older version made the document', async () => {
    expect(await said('weak_password', {}, 'create')).toBe('Choose a password of at least 8 characters, with a capital letter, a small letter and a digit.')
    expect(await said('made_by_older_version')).toBe('“Thesis” was made by an older version of claudia. This version can’t open it.')
    expect(await said('held')).toBe('in the device’s words')
  })

  it('learns of an older document by its name, without asking the device, unless a new one has the name too', async () => {
    const { form } = formOn([], { older: ['Thesis'] })
    await form.go('open')
    expect(form.error.value).toBe('“Thesis” was made by an older version of claudia. This version can’t open it.')
    expect(openOnDevice).not.toHaveBeenCalled()
    const both = formOn([THESIS], { older: ['Thesis'] })
    await both.form.go('open')
    expect(both.opened).toHaveBeenCalled()
    await form.go('create')
    expect(openOnDevice).toHaveBeenCalledTimes(2)
  })

  it('has no way back in on a claudia device yet', () => {
    expect(formOn().form.canRecover.value).toBe(false)
    expect(formOn([THESIS], { onDevice: false }).form.canRecover.value).toBe(true)
  })
})

describe('coming in with a one-time code', () => {
  /** The form filled in as Ben, who has a code. */
  function bens() {
    const { form, opened } = formOn()
    form.user.value = 'Ben'
    form.withCode.value = true
    form.code.value = ' k7qm-4pxr '
    return { form, opened }
  }

  it('[must not break: E18.14] sends the code and the password he chose, and forgets the code', async () => {
    const { form, opened } = bens()
    await form.go('open')
    expect(openOnDevice).toHaveBeenCalledWith(expect.objectContaining({ doc: 'a-1', user: 'Ben', password: 'Thesis-2027', code: 'k7qm-4pxr' }))
    expect(opened).toHaveBeenCalled()
    expect([form.code.value, form.withCode.value]).toEqual(['', false])
    await form.go('open')
    expect(openOnDevice).toHaveBeenLastCalledWith(expect.objectContaining({ code: undefined }))
  })

  it('says what is wrong with the code under its field, and keeps what was typed', async () => {
    const { form, opened } = bens()
    for (const [code, words] of [
      ['code_wrong', 'This isn’t the code for Ben. Check the code and the name.'],
      ['code_used', 'This code has already been used. If that wasn’t you, tell the person who invited you.'],
      ['code_replaced', 'This code has been replaced by a newer one. Ask for the new code.'],
    ]) {
      openOnDevice.mockRejectedValueOnce({ code, message: 'no' })
      await form.go('open')
      expect([form.codeError.value, form.error.value, form.code.value]).toEqual([words, '', ' k7qm-4pxr '])
    }
    openOnDevice.mockRejectedValueOnce({ code: 'weak_password', message: 'no' })
    await form.go('open')
    expect([form.codeError.value, form.error.value]).toEqual(['', 'Choose a password of at least 8 characters, with a capital letter, a small letter and a digit.'])
    expect(opened).not.toHaveBeenCalled()
  })

  it('asks for a code that is missing before it asks the device', async () => {
    const { form } = bens()
    form.code.value = ' '
    await form.go('open')
    expect(form.error.value).toBe('Fill in the document, your name, the one-time code and a password.')
    expect(openOnDevice).not.toHaveBeenCalled()
  })

  it('[must not break: E18.14] is what a document that has just arrived asks for, and none chosen instead', () => {
    const { form } = formOn([THESIS, listed('b-2', 'Diary')])
    form.hasArrived('a-1')
    form.choose('a-1', 'composes')
    expect(form.withCode.value, 'the list comes later than the document').toBe(true)
    form.code.value = 'AAAA-AAAA'
    form.choose('b-2', 'composes')
    expect(form.withCode.value).toBe(false)
    // By hand, it is for whatever is chosen.
    form.withCode.value = true
    form.choose('a-1', 'composes')
    expect(form.withCode.value).toBe(true)
    form.hasArrived('b-2')
    expect(form.code.value, 'typed for another document').toBe('')
  })

  it('is not asked for to start a new document', () => {
    const { form } = formOn()
    form.hasArrived('a-1')
    form.startNew()
    expect([form.withCode.value, form.startingNew.value, form.doc.value]).toEqual([false, true, ''])
  })

  it('stays asked for by who said that they have one, whatever document they choose', () => {
    const { form } = bens()
    form.choose('a-1', 'composes')
    expect(form.withCode.value).toBe(true)
  })

  it('is offered on a claudia device only', () => {
    expect(formOn().form.takesCodes.value).toBe(true)
    expect(formOn([THESIS], { onDevice: false }).form.takesCodes.value).toBe(false)
  })
})
