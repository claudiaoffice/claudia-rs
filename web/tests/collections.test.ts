import { describe, expect, it } from 'vitest'
import { computed, ref } from 'vue'
import { useCollections } from '~/lib/collections'
import { keyOf, listCollections, listMine } from '~/lib/mine'

function memoryStorage() {
  const map = new Map<string, string>()
  return { getItem: (k: string) => map.get(k) ?? null, setItem: (k: string, v: string) => void map.set(k, v), removeItem: (k: string) => void map.delete(k) }
}

const HERE = 'http://127.0.0.1:8765'
const budget = { origin: HERE, app: 'computes', id: 'budget' }
const notes = { origin: HERE, app: 'composes', id: 'notes' }

function make(windowApp: string | null = null) {
  const store = memoryStorage()
  const own = ref(windowApp)
  return { store, own, c: useCollections({ windowApp: computed(() => own.value), store }) }
}

function dragEvent() {
  const data = new Map<string, string>()
  return {
    dataTransfer: { setData: (type: string, value: string) => void data.set(type, value), getData: (type: string) => data.get(type) ?? '', effectAllowed: 'none' },
  } as unknown as DragEvent
}

describe('the documents and collections of the start page', () => {
  it('remembers an opened document in Mine, and forgets it', () => {
    const { c, store } = make()
    c.remember(budget)
    expect(c.mine.value.map((e) => e.id)).toEqual(['budget'])
    c.forget(keyOf(budget))
    expect(c.mine.value).toEqual([])
    expect(listMine(store)).toEqual([])
  })
  it('makes a collection, and none for a name left blank', () => {
    const { c } = make()
    c.make('  ')
    expect(c.collections.value).toEqual([])
    c.make(' Finance ')
    expect(c.collections.value.map((x) => x.name)).toEqual(['Finance'])
  })
  it('puts a document in and out of a collection', () => {
    const { c, store } = make()
    c.make('Finance')
    c.toggle('Finance', keyOf(budget))
    expect(c.isIn('Finance', keyOf(budget))).toBe(true)
    c.setIn('Finance', keyOf(budget), false)
    expect(c.isIn('Finance', keyOf(budget))).toBe(false)
    expect(listCollections(store)[0]?.entries).toEqual([])
  })
  it('makes a collection from a row’s menu with the document already in it', () => {
    const { c } = make()
    c.newWith(keyOf(notes), ' ')
    expect(c.collections.value).toEqual([])
    c.newWith(keyOf(notes), 'Travel')
    expect(c.isIn('Travel', keyOf(notes))).toBe(true)
  })
  it('opens one row’s menu at a time, and closes it when chosen again', () => {
    const { c } = make()
    expect(c.toggleMenu('mine a')).toBe(true)
    expect(c.toggleMenu('place b')).toBe(true)
    expect(c.menuFor.value).toBe('place b')
    expect(c.toggleMenu('place b')).toBe(false)
    expect(c.menuFor.value).toBeNull()
  })
  it('puts a dragged document into the collection it is dropped on', () => {
    const { c } = make()
    c.make('Finance')
    const event = dragEvent()
    c.dragStart(event, keyOf(budget))
    c.dropOn('Finance', event)
    expect(c.isIn('Finance', keyOf(budget))).toBe(true)
  })
  it('shows a collection, shows all again when it is chosen again, and when it is removed', () => {
    const { c } = make()
    c.make('Finance')
    c.show('Finance')
    expect(c.shown.value).toBe('Finance')
    c.show('Finance')
    expect(c.shown.value).toBeNull()
    c.show('Finance')
    c.drop('Finance')
    expect(c.shown.value).toBeNull()
    expect(c.collections.value).toEqual([])
  })
  it('counts only the window’s own app in a desktop window', () => {
    const { c, own } = make('computes')
    const keys = [keyOf(budget), keyOf(notes)]
    expect(c.countIn(keys)).toBe(1)
    own.value = null
    expect(c.countIn(keys)).toBe(2)
  })
})
