// The form of the front page that opens a document, creates one or comes back in with the recovery key: what was typed, which
// document it means, and signing in. `DocumentForm.vue` shows it; `OpenDialog.vue` arranges it beside the lists.
import { computed, ref, shallowRef, watch, type Ref } from 'vue'
import { documentToOpen, labelOf } from './document-choice'
import { translate as t } from './i18n'
import { currentLocale } from './locale'
import { useLoginWait } from './login-wait'
import { appOfAddress, openSession, type AnySession, type Listed, type ServerSession } from './open'
import { Link, socketUrl } from './protocol'
import type { MadeDocument, NewDocumentFields } from './file-import'
import { openOnDevice, type DeviceOpening } from './protocol-4/opening'
import { remember } from './storage'
import { fetchTemplates, needsChoice, startFromTemplate, type TemplateCard } from './templates'

/** What the form needs of the page around it. */
export interface DocumentFormOptions {
  /** The bare host the documents are on. */
  server: Ref<string>
  origin: Ref<string>
  /** The app of the desktop window the page is in; `null` in a browser tab. */
  windowApp: Ref<string | null>
  /** The documents the server lists. */
  documents: Ref<Listed[]>
  /** The names of the documents an older version of claudia made, which nobody can open. */
  madeByOlderVersion: Ref<string[]>
  /** The first look at the server: what was typed is looked up in it. */
  listed: () => Promise<void>
  /** Whether what is opened here is on the person's own claudia device (Taiga #1048). */
  onDevice: () => boolean
  /** Asks which file to go on with, for a document with several (D3229): whether there is something to ask. */
  asksWhichFile: (id: string, name: string) => Promise<boolean>
  /** Keeps that the document was opened, for Mine. */
  keepOpened: (app: string, id: string) => void
  opened: (session: AnySession) => void
}

/** What is said of a document that an older version of claudia made. */
function olderVersionWords(document: string): string {
  return t('“{doc}” was made by an older version of claudia. This version can’t open it.', { doc: document })
}

/** Why the person's claudia didn't let them in to `document`, in the form's words; `null` for any other refusal. Whether it
 *  was the name or the password is never said, as the device doesn't tell. */
function refusedWords(code: string | undefined, signedIn: string | null, document: string): string | null {
  switch (code) {
    case 'unauthorized':
      return t('The name or password is not right.')
    case 'signed_in_as_another':
      return t('{user} has opened “{doc}” on this computer. To open it as someone else, start claudia again.', { user: signedIn ?? '', doc: document })
    case 'weak_password':
      return t('Choose a password of at least 8 characters, with a capital letter, a small letter and a digit.')
    case 'made_by_older_version':
      return olderVersionWords(document)
    case 'made_by_newer_version':
      return t('“{doc}” needs a newer version of claudia. This version can’t open it.', { doc: document })
    default:
      return null
  }
}

/** Why a one-time code of `user` lets nobody in, in the form's words; `null` for any other refusal. */
function codeWords(code: string | undefined, user: string): string | null {
  switch (code) {
    case 'code_wrong':
      return t('This isn’t the code for {user}. Check the code and the name.', { user })
    case 'code_used':
      return t('This code has already been used. If that wasn’t you, tell the person who invited you.')
    case 'code_replaced':
      return t('This code has been replaced by a newer one. Ask for the new code.')
    default:
      return null
  }
}

export function useDocumentForm(options: DocumentFormOptions) {
  const { server, origin, windowApp, documents } = options
  const doc = ref(new URLSearchParams(location.search).get('doc') ?? '')
  /** The id of the document chosen from a list, while the field says what it is called; '' for a name typed by hand. */
  const chosen = ref('')
  const user = ref('')
  const password = ref('')
  const error = ref('')
  const wait = useLoginWait() // failed logins make the next one wait (D1266)
  const busy = ref(false)
  /** The recovery key of a document that was just made, shown before the person goes in (the session waits here). */
  const fresh = shallowRef<{ session: ServerSession; key: string } | null>(null)
  /** "I forgot my password": the form that comes in with the recovery key. */
  const recovering = ref(false)
  const recoveryKey = ref('')
  /** "I have a one-time code": the form for the first time somebody opens a document they were invited to (Taiga #1214). */
  const withCode = ref(false)
  const code = ref('')
  /** The document that has just come from another device, which asks for a code by itself; '' for none. */
  const arrived = ref('')
  /** What is wrong with the code, said under its field. */
  const codeError = ref('')
  const takesCodes = computed(() => options.onDevice())
  /** Whether there is a way back in for who forgot their password: not on a claudia device before E18.9. */
  const canRecover = computed(() => !options.onDevice())
  /** The app of the document chosen from a list (its address names the app, D431); '' for a name typed by hand. */
  const docApp = ref('')
  /** The kind of a new document: asked every time on a server of several apps (sheet 10), unless the address names an app (D1681). */
  const newApp = ref(appOfAddress(location.search))
  /** File ▸ New (D503): the "start a new one" part of the form is marked until something else is done. */
  const startingNew = ref(false)

  /** The document the field means, or why it means none; its id, '' when it means none. */
  const meant = computed(() => documentToOpen(doc.value, chosen.value, documents.value))
  const meantId = computed(() => ('id' in meant.value ? meant.value.id : ''))
  /** Show the session at last. (What a new document starts with — a table's first sheet, a text's language — the server
   * made when it created it, as nobody's undo step: UX-33.) */
  async function enter(session: ServerSession) {
    remember('claudia.user', user.value.trim())
    remember('claudia.doc', doc.value.trim())
    options.keepOpened(session.state.app, session.state.doc || doc.value.trim())
    options.opened(session)
  }

  /** A document from a list: its id, whose name the field shows, and its app (the address names it, D431). */
  function choose(id: string, docAppName: string) {
    const listing = documents.value.find((d) => d.id === id && d.app === docAppName)
    doc.value = listing ? labelOf(listing) : id
    chosen.value = id
    docApp.value = docAppName
    startingNew.value = false
    // The code was for the document that came, not for one chosen instead.
    if (arrived.value && arrived.value !== id) withCode.value = false
  }

  /** The document `id` has just come from another device. Who opens it for the first time was invited and has a code; who has a
   * password goes Back. (The device can't tell: who is invited is sealed from E18.9 on.) */
  function hasArrived(id: string) {
    withCode.value = true
    code.value = ''
    arrived.value = id
  }
  watch(withCode, (on) => {
    if (!on) arrived.value = ''
  }, { flush: 'sync' })

  /** File ▸ New (D503): a new document starts with its name, and nobody was invited to it. */
  function startNew() {
    error.value = doc.value = ''
    withCode.value = false
    startingNew.value = true
  }

  // A name typed by hand belongs to whichever app has a document of that name here (the old address then decides); in
  // a desktop window it is always a document of the window's app (D444).
  watch(doc, () => {
    const own = windowApp.value
    const id = meantId.value
    if (id !== chosen.value) chosen.value = ''
    const named = documents.value.filter((d) => d.id === id && (!own || d.app === own))
    if (!named.some((d) => d.app === docApp.value)) docApp.value = named.length === 1 ? (named[0]?.app ?? '') : (own ?? '')
  })

  /** The templates of New presentation while it is asked which one (E10.22, D1538); `null` while it is not. */
  const templateChoice = ref<TemplateCard[] | null>(null)
  const templateError = ref('')

  /** Create document. A new presentation on a server that has templates besides the built-in one asks which to start
   * from; anything else, and a server that cannot list its templates, creates as it always did. The fields are checked
   * first, so that nobody chooses a template and then learns that the name was missing. */
  async function create() {
    await options.listed()
    if (newApp.value === 'creates' && doc.value.trim() && user.value.trim() && password.value) {
      const found = await fetchTemplates(origin.value, currentLocale())
      if ('templates' in found && needsChoice(found.templates)) {
        templateError.value = ''
        templateChoice.value = found.templates
        return
      }
    }
    await go('create')
  }

  /** The template was chosen: the server makes the presentation it starts, and the usual create picks it up. */
  async function createFromTemplate(id: string) {
    templateError.value = ''
    busy.value = true
    const started = await startFromTemplate(origin.value, id, currentLocale())
    busy.value = false
    if ('error' in started) {
      templateError.value = started.error
      return
    }
    await go('create', started.upload)
    if (error.value) templateError.value = error.value
    else templateChoice.value = null
  }

  function proceed() {
    const waiting = fresh.value
    fresh.value = null
    if (waiting) void enter(waiting.session)
  }

  /** Opens a document on the person's claudia device, or creates one there, and shows it. */
  async function openHere(typed: Pick<DeviceOpening, 'doc' | 'name' | 'create' | 'import' | 'user' | 'password' | 'code'>) {
    const session = await openOnDevice({
      ...typed,
      doc: typed.create ? 'new' : typed.doc,
      url: (id) => socketUrl(id, { protocol: location.protocol, host: server.value }),
      locale: currentLocale(),
    })
    remember('claudia.user', typed.user)
    remember('claudia.doc', session.state.doc)
    options.opened(session)
  }

  /** Makes the document of a file the device has read, which `token` names (D3255), and shows it. */
  async function importDocument(token: string, fields: NewDocumentFields): Promise<MadeDocument> {
    const [name, author] = [fields.name.trim(), fields.user.trim()]
    if (!name || !author || !fields.password) return { words: t('Fill in the document, your name and your password.'), ofPassword: !fields.password }
    try {
      await openHere({ doc: 'new', create: true, name, import: token, user: author, password: fields.password })
      return 'made'
    } catch (error) {
      const { code, message } = error as { code?: string; message?: string }
      if (code === 'import_gone') return code
      if (code === 'closed') return { words: t('The connection to your device was lost.'), ofPassword: false }
      return { words: refusedWords(code, null, name) ?? message ?? t('Could not connect.'), ofPassword: code === 'weak_password' }
    }
  }

  /**
   * Connect. `how` decides the first connection only (the one that finds out what the document is): it creates the
   * document, or comes in with the recovery key and the new password. Every later connection (the session's own, and its
   * reconnects) is an ordinary login with what the person typed, which by then is right. `template` is the presentation the
   * server made of a template, which a new one starts from.
   */
  async function go(how: 'open' | 'create' | 'recover', template?: string) {
    error.value = ''
    codeError.value = ''
    if (wait.waiting.value) return // the server would refuse it anyway, and a wait that is running is not to be restarted
    startingNew.value = false
    await options.listed() // what was typed is looked up in it
    if (how === 'create' && !newApp.value) {
      error.value = t('Choose Table, Text or Slides first.')
      return
    }
    const usesCode = how === 'open' && withCode.value
    if (usesCode && (!doc.value.trim() || !user.value.trim() || !password.value || !code.value.trim())) {
      error.value = t('Fill in the document, your name, the one-time code and a password.')
      return
    }
    const missing = !doc.value.trim() || !user.value.trim() || !password.value || (how === 'recover' && !recoveryKey.value.trim())
    if (missing) {
      error.value =
        how === 'recover'
          ? t('Fill in the document, your name, the recovery key and a new password.')
          : t('Fill in the document, your name and your password.')
      return
    }
    // A new document is called what was typed; any other is the one that means (a claudia device's ids are not names).
    const target = how === 'create' ? { id: doc.value.trim() } : meant.value
    if (how === 'open' && 'id' in target && !documents.value.some((d) => d.id === target.id) && options.madeByOlderVersion.value.includes(doc.value.trim())) {
      error.value = olderVersionWords(doc.value.trim())
      return
    }
    if ('error' in target) {
      error.value = target.error
      return
    }
    busy.value = true
    let first = true
    const factory = () => {
      const link = new Link({
        url: socketUrl(target.id, { protocol: location.protocol, host: server.value }, (how === 'create' ? newApp.value : docApp.value) || undefined),
        user: user.value.trim(),
        password: password.value,
        create: how === 'create' && first,
        upload: how === 'create' && first ? template : undefined,
        keepOriginal: template === undefined ? undefined : false,
        recoveryKey: how === 'recover' && first ? recoveryKey.value.trim() : undefined,
        locale: currentLocale(),
      })
      first = false
      return link
    }
    let session: ServerSession | null = null
    try {
      // A document is opened or created on the window's claudia device, on protocol 4 (Taiga #1048); a refusal is
      // final and shown below. Protocol 3 stays only for what the device does not do (a recovery key, a template) and
      // the dialog inside a protocol 3 document (modal, not `onDevice`), until protocol 3 is removed.
      if (how !== 'recover' && template === undefined && options.onDevice()) {
        if (how === 'open' && (await options.asksWhichFile(target.id, doc.value.trim()))) return
        const name = how === 'create' ? doc.value.trim() : undefined
        const typedCode = usesCode ? code.value.trim() : undefined
        await openHere({ doc: target.id, name, create: how === 'create', user: user.value.trim(), password: password.value, code: typedCode })
        code.value = ''
        withCode.value = false
        return
      }
      session = await openSession(factory, { host: server.value })
      recoveryKey.value = ''
      const key = session.justCreated ? await session.newRecoveryKey({ quiet: true }) : null
      if (key) fresh.value = { session, key }
      else await enter(session)
    } catch (e) {
      const failure = e as { code?: string; message?: string; retryAfter?: number; signedIn?: string | null } | null // a ProtocolError, or whatever a link threw
      const refused = how !== 'recover' && options.onDevice() ? refusedWords(failure?.code, failure?.signedIn ?? null, doc.value.trim()) : null
      const wrongCode = usesCode ? codeWords(failure?.code, user.value.trim()) : null
      if (wrongCode !== null) {
        codeError.value = wrongCode
        return
      }
      if (failure?.code === 'too_many_tries' && failure.retryAfter) wait.begin(failure.retryAfter)
      else wait.clear()
      error.value =
        failure?.code === 'too_many_tries'
          ? ''
          : refused !== null
          ? refused
          : failure?.code === 'unauthorized'
          ? how === 'create'
            ? t('That document exists already — or the name or password is not acceptable. Try Open.')
            : how === 'recover'
              ? t('That recovery key does not fit this document.')
              : t('The name or password is not right (or there is no such document).')
          : (failure?.message ?? t('Could not connect.'))
      session?.close()
    } finally {
      busy.value = false
    }
  }

  return {
    doc, user, password, error, wait, busy, fresh, canRecover, recovering, recoveryKey, takesCodes, withCode, code, codeError, docApp, newApp, startingNew, meantId,
    templateChoice, templateError, choose, hasArrived, startNew, create, createFromTemplate, proceed, go, importDocument,
  }
}

export type DocumentForm = ReturnType<typeof useDocumentForm>
