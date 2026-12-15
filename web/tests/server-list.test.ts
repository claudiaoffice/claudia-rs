import { describe, expect, it } from 'vitest'
import { computed, nextTick, ref } from 'vue'
import { hostOf, useServerList, type ServerShell } from '~/lib/server-list'
import { list } from '~/lib/server-bookmarks'
import type { Bookmark } from '~/lib/server-bookmarks'

function memoryStorage() {
  const map = new Map<string, string>()
  return { getItem: (k: string) => map.get(k) ?? null, setItem: (k: string, v: string) => void map.set(k, v), removeItem: (k: string) => void map.delete(k) }
}

const HERE = 'http://127.0.0.1:8765'
const THERE = 'https://team.example.org'

function shellWith(servers: Bookmark[] | null, ready = true) {
  const sent: Bookmark[][] = []
  const connected: string[] = []
  const shell: ServerShell = {
    ready,
    hasServerList: true,
    servers,
    canConnect: true,
    connect: (address: string) => void connected.push(address),
    sendServers: (list: Bookmark[]) => void sent.push(list),
  }
  return { shell, sent, connected }
}

function browserList(storage = memoryStorage()) {
  const went: string[] = []
  const servers = useServerList({
    origin: computed(() => HERE),
    shell: ref(null),
    inShell: false,
    protocol: 'http:',
    navigate: (url) => void went.push(url),
    storage,
  })
  return { servers, went, storage }
}

describe('the server list in a browser', () => {
  it('bookmarks the server this page is on under the label the server suggests, once', () => {
    const { servers, storage } = browserList()
    servers.offerLabel('Ann’s server')
    servers.settle()
    expect(list(storage)).toEqual([{ origin: HERE, label: 'Ann’s server', custom: false }])
    expect(servers.placeLabel.value).toBe('Ann’s server')
  })
  it('names a server that is not bookmarked by its host', () => {
    const { servers } = browserList()
    expect(servers.placeLabel.value).toBe('127.0.0.1:8765')
  })
  it('goes to another server by a full navigation, and stays for its own', () => {
    const { servers, went } = browserList()
    servers.switchTo({ origin: HERE, label: 'here' })
    servers.switchTo({ origin: THERE, label: 'team' })
    expect(went).toEqual([`${THERE}/`])
  })
  it('goes to an address typed by hand, and asks for one when nothing was typed', () => {
    const { servers, went } = browserList()
    servers.goToTyped('  ')
    expect(servers.connectError.value).toBe('Type a server address.')
    servers.startConnect()
    expect(servers.connectError.value).toBe('')
    servers.goToTyped('team.example.org:8420')
    expect(went).toEqual(['http://team.example.org:8420/'])
  })
  it('renames a bookmark in this browser', () => {
    const { servers, storage } = browserList()
    servers.offerLabel('here')
    servers.settle()
    servers.rename(HERE, 'Office')
    expect(list(storage)[0]?.label).toBe('Office')
    expect(servers.placeLabel.value).toBe('Office')
  })
  it('opens a document of another place on that place’s page', () => {
    const { servers, went } = browserList()
    servers.openOn(THERE, `${THERE}/?doc=notes`)
    expect(went).toEqual([`${THERE}/?doc=notes`])
  })
})

describe('the server list in a desktop shell', () => {
  function shellList(servers: Bookmark[] | null, ready = true) {
    const fake = shellWith(servers, ready)
    const went: string[] = []
    const list = useServerList({
      origin: computed(() => HERE),
      shell: ref(fake.shell),
      inShell: true,
      protocol: 'http:',
      navigate: (url) => void went.push(url),
      storage: memoryStorage(),
    })
    return { ...fake, list, went }
  }
  it('shows the shell’s servers and leaves connecting to the shell', () => {
    const { list, connected, went } = shellList([{ origin: THERE, label: 'team' }])
    expect(list.bookmarks.value.map((b) => b.label)).toEqual(['team'])
    list.switchTo({ origin: THERE, label: 'team' })
    expect(connected).toEqual([THERE])
    expect(list.connectPending.value).toBe(true)
    expect(went).toEqual([])
  })
  it('says why the shell could not connect, and is no longer waiting', () => {
    const { list } = shellList([])
    list.connectInShell(THERE)
    list.connectFailed('No server answers there.')
    expect(list.connectPending.value).toBe(false)
    expect(list.connectError.value).toBe('No server answers there.')
  })
  it('refreshes the label of the shell’s entry, but not before the shell is ready', () => {
    const fake = shellWith([{ origin: HERE, label: '127.0.0.1:8765' }], false)
    const shell = ref<ServerShell | null>(fake.shell)
    const list = useServerList({ origin: computed(() => HERE), shell, inShell: true, protocol: 'http:', navigate: () => {}, storage: memoryStorage() })
    list.offerLabel('Ann’s server')
    list.settle()
    expect(fake.sent).toEqual([])
    shell.value = { ...fake.shell, ready: true }
    list.settle()
    expect(fake.sent).toEqual([[{ origin: HERE, label: 'Ann’s server' }]])
  })
  it('settles by itself once the shell has sent its list', async () => {
    const fake = shellWith(null)
    const shell = ref<ServerShell | null>(fake.shell)
    const list = useServerList({ origin: computed(() => HERE), shell, inShell: true, protocol: 'http:', navigate: () => {}, storage: memoryStorage() })
    list.offerLabel('Ann’s server')
    list.settle()
    expect(fake.sent).toEqual([])
    shell.value = { ...fake.shell, servers: [{ origin: HERE, label: 'here' }] }
    await nextTick()
    expect(fake.sent).toEqual([[{ origin: HERE, label: 'Ann’s server' }]])
  })
  it('renames through the shell', () => {
    const { list, sent } = shellList([{ origin: THERE, label: 'team' }])
    list.rename(THERE, 'Team')
    expect(sent).toEqual([[{ origin: THERE, label: 'Team', custom: true }]])
  })
  it('hands a typed address to the shell as typed', () => {
    const { list, connected } = shellList([])
    list.goToTyped('team.example.org')
    expect(connected).toEqual(['team.example.org'])
  })
})

describe('hostOf', () => {
  it('is the host of an origin, or what it was given when that is no address', () => {
    expect(hostOf(THERE)).toBe('team.example.org')
    expect(hostOf('not an address')).toBe('not an address')
  })
})
