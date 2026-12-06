import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { canManageNow, friendlyLabel, indicatorLabel, manageUrl, resolveOrigin, statusWord } from '~/lib/connection'
import type { Bookmark } from '~/lib/server-bookmarks'

describe('resolveOrigin', () => {
  it('builds the origin from the session\'s own host when it has one', () => {
    expect(resolveOrigin('demo.claudiaoffice.de:8420', 'https:', 'app.example.com')).toBe('https://demo.claudiaoffice.de:8420')
  })
  it('falls back to the page\'s own host before a session has one', () => {
    expect(resolveOrigin('', 'https:', 'app.example.com')).toBe('https://app.example.com')
  })
})

describe('friendlyLabel', () => {
  const bookmarks: Bookmark[] = [{ origin: 'https://demo.claudiaoffice.de', label: "tobi's server", custom: true }]

  it('uses a bookmark\'s own label when one exists for that origin', () => {
    expect(friendlyLabel('https://demo.claudiaoffice.de', 'demo.claudiaoffice.de', bookmarks)).toBe("tobi's server")
  })
  it('falls back to the bare host when the server was never bookmarked', () => {
    expect(friendlyLabel('http://127.0.0.1:8420', '127.0.0.1:8420', bookmarks)).toBe('127.0.0.1:8420')
  })
})

describe('statusWord', () => {
  it.each([
    ['open', 'Connected'],
    ['reconnecting', 'Reconnecting…'],
    ['connecting', 'Connecting…'],
    ['closed', 'Offline'],
    ['idle', 'Offline'],
  ] as const)('%s -> %s', (status, word) => {
    expect(statusWord(status)).toBe(word)
  })
})

describe('indicatorLabel', () => {
  it('says healthy when open', () => {
    expect(indicatorLabel("tobi's server", 'open')).toBe("Connection to tobi's server: healthy. Show details.")
  })
  it('says reconnecting while reconnecting or connecting', () => {
    expect(indicatorLabel("tobi's server", 'reconnecting')).toContain('reconnecting')
    expect(indicatorLabel("tobi's server", 'connecting')).toContain('reconnecting')
  })
  it('says offline once closed', () => {
    expect(indicatorLabel("tobi's server", 'closed')).toContain('offline')
  })
  // E11.6 (debt review 2026-12-06, Q3): the state used to go into the sentence as an English word, so a German screen
  // reader heard "Verbindung zu …: healthy". Each state is now a whole sentence of its own, translated as one.
  it.each(['open', 'reconnecting', 'connecting', 'closed', 'idle'] as const)('is one whole sentence the German catalogue translates (%s)', (status) => {
    const german = JSON.parse(readFileSync(new URL('../public/i18n/de.json', import.meta.url), 'utf8')) as Record<string, string>
    const msgid = indicatorLabel('{label}', status) // the label put back as its own placeholder gives the msgid
    expect(german[msgid], msgid).toBeTruthy()
    expect(german[msgid]).not.toMatch(/healthy|reconnecting|offline/)
  })
})

describe('manageUrl', () => {
  it('is that server\'s own settings pages', () => {
    expect(manageUrl('https://demo.claudiaoffice.de')).toBe('https://demo.claudiaoffice.de/admin/')
  })
})

describe('canManageNow', () => {
  it('is true once the connection is open', () => {
    expect(canManageNow('open')).toBe(true)
  })

  it('is false while reconnecting, connecting, closed or idle — "Manage this server…" would be misleading there', () => {
    expect(canManageNow('reconnecting')).toBe(false)
    expect(canManageNow('connecting')).toBe(false)
    expect(canManageNow('closed')).toBe(false)
    expect(canManageNow('idle')).toBe(false)
  })
})
