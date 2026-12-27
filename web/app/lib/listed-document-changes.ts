// What the front page changes of a listed document that is not open: its description and tags, and deleting it.
import { ref, type Ref } from 'vue'
import { translate as t } from './i18n'
import { currentLocale } from './locale'
import { deleteFromServer, saveDetails, type Listed } from './open'
import { Link, socketUrl } from './protocol'

/** What the changes need of the page around them. */
export interface ListedDocumentOptions {
  server: Ref<string>
  documents: Ref<Listed[]>
  /** The name in the form: whoever confirmed a change is offered there next. */
  user: Ref<string>
  /** What the page says was done. */
  notice: Ref<string>
  /** Takes the deleted document out of Mine and the collections. */
  forget: (app: string, id: string) => void
}

export function useListedDocumentChanges(options: ListedDocumentOptions) {
  // Details… of a document (sheet 10): its description and tags, changed from the list without opening it.
  const editing = ref<{ id: string; app: string; description: string; tags: string[] } | null>(null)
  const detailsError = ref('')
  const detailsBusy = ref(false)
  /** A connection to a document of the list that is not open, as the person who confirms something about it. */
  function linkTo(target: { id: string; app: string }, as: { user: string; password: string }): () => Link {
    return () =>
      new Link({
        url: socketUrl(target.id, { protocol: location.protocol, host: options.server.value }, target.app || undefined),
        user: as.user,
        password: as.password,
        locale: currentLocale(),
      })
  }
  function editDetails(id: string, app: string) {
    const listed = options.documents.value.find((d) => d.id === id && d.app === app)
    detailsError.value = ''
    editing.value = { id, app, description: listed?.description ?? '', tags: [...(listed?.tags ?? [])] }
  }
  async function saveEditing(values: { user: string; password: string; description: string; tags: string[] }) {
    const target = editing.value
    if (!target) return
    detailsBusy.value = true
    detailsError.value = ''
    const saved = await saveDetails(linkTo(target, values), values.password, values.description, values.tags)
    detailsBusy.value = false
    if ('error' in saved) {
      detailsError.value = saved.error
      return
    }
    options.user.value = values.user
    options.documents.value = options.documents.value.map((d) => (d.id === target.id && d.app === target.app ? { ...d, ...saved } : d))
    editing.value = null
    options.notice.value = t('The description and tags of {id} are saved.', { id: target.id })
  }
  /** The document whose Delete was pressed in the list on this server (D1608), and how deleting it goes. */
  const deleting = ref<{ id: string; app: string } | null>(null)
  const deleteError = ref('')
  const deleteBusy = ref(false)
  function askDelete(d: Listed) {
    deleteError.value = ''
    deleting.value = { id: d.id, app: d.app }
  }
  async function deleteListed(values: { user: string; password: string }) {
    const target = deleting.value
    if (!target) return
    deleteBusy.value = true
    deleteError.value = ''
    const done = await deleteFromServer(linkTo(target, values), values.password)
    deleteBusy.value = false
    if ('error' in done) {
      deleteError.value = done.error
      return
    }
    options.user.value = values.user
    options.documents.value = options.documents.value.filter((d) => !(d.id === target.id && d.app === target.app))
    options.forget(target.app, target.id)
    deleting.value = null
    options.notice.value = t('{id} is deleted from the server.', { id: target.id })
  }

  return { editing, detailsError, detailsBusy, editDetails, saveEditing, deleting, deleteError, deleteBusy, askDelete, deleteListed }
}
