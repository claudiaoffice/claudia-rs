// Server settings ▸ Fonts for fonts got from font sources (E3.13 slice d, d3; D1803, D1804, D1805): the space line, a
// got collection's card, and the words of Remove collection…, as the pure functions of `admin-fonts.ts` make them.
import { describe, expect, it } from 'vitest'
import {
  changedRemoval,
  collectionMeta,
  collectionSource,
  collectionSummary,
  limitFromMegabytes,
  removalDeleted,
  removalTitle,
  removalWords,
  spaceLine,
  spaceShare,
  type FontCollectionView,
} from '~/lib/admin-fonts'
import { createAdminApi } from '~/lib/admin-api'
import { createTranslator } from '~/lib/i18n'

const t = createTranslator({})
const MB = 1024 * 1024
const GB = 1024 * MB

const lato: FontCollectionView = {
  id: 'lato-google-fonts',
  name: 'Lato · Google Fonts',
  origin: 'added',
  editable: true,
  licence: 'OFL-1.1',
  may_go: 'anywhere',
  families: ['Lato'],
  files: 2,
  problems: 0,
  added_by: '',
  added: '2026-12-01',
  source: 'https://github.com/google/fonts/tree/3be84ec/ofl/lato',
  version: 'google/fonts@3be84ec',
  got: true,
}
const house: FontCollectionView = { ...lato, id: 'house', name: 'City house fonts', families: ['Hausschrift Sans', 'Hausschrift Serif'], added_by: 'anna', added: '2026-11-15', source: '', version: '', got: false }

describe('the space fonts got from font sources take (D1803)', () => {
  it('says how much is used of the limit, as the board does', () => {
    expect(spaceLine({ on: true, used: 140 * MB, limit: 2 * GB }, t)).toBe('Fonts got from font sources: 140 MB of 2 GB')
    expect(spaceLine({ on: true, used: 0, limit: 500 * MB }, t)).toBe('Fonts got from font sources: 0 MB of 500 MB')
  })


  it('fills the bar by the share used, never past full', () => {
    expect(spaceShare({ on: true, used: 512 * MB, limit: 2 * GB })).toBe(0.25)
    expect(spaceShare({ on: true, used: 3 * GB, limit: 2 * GB })).toBe(1)
  })

  it('reads a new limit given in megabytes, and nothing that is not a number', () => {
    expect(limitFromMegabytes('500')).toBe(500 * MB)
    expect(limitFromMegabytes(' 2048 ')).toBe(2 * GB)
    expect(limitFromMegabytes('1,5')).toBeNull()
    expect(limitFromMegabytes('lots')).toBeNull()
    expect(limitFromMegabytes('')).toBeNull()
  })
})

describe('a collection got from a font source (D1804)', () => {
  it('says its families and licence, that it was got on request and when, and from where, naming no person', () => {
    expect(collectionSummary(lato, t)).toBe('1 family · OFL-1.1')
    expect(collectionMeta(lato, t)).toBe('Got on request, 2026-12-01.')
    expect(collectionSource(lato, t)).toBe('from google/fonts@3be84ec')
  })

  it('says nothing of a source for a collection an administrator added', () => {
    expect(collectionMeta(house, t)).toBe('Added by anna, 2026-11-15.')
    expect(collectionSource(house, t)).toBe('')
  })
})

describe('Remove collection… (D1805)', () => {
  it('asks in its title', () => {
    expect(removalTitle(lato, t)).toBe('Remove Lato · Google Fonts?')
  })

  it('[must not break: E3.13] says what goes, how many documents open now will show a stand-in, and offers Get again for a got font', () => {
    // The key risk of removing a collection for real: the administrator is not told what is lost before it is.
    expect(removalWords(lato, { files: 2, bytes: 1.2 * MB, open_documents: 2 }, true, t)).toEqual([
      'Lato will no longer be on this server.',
      '2 documents open now ask for Lato: they will show a stand-in instead and offer Get again.',
      'Their text is not changed.',
    ])
    expect(removalDeleted({ files: 2, bytes: 1.2 * MB, open_documents: 2 }, t)).toBe(
      "Deleted from the server's disk: 2 font files (1.2 MB) and their copies for browsers.",
    )
  })

  it('says it for one document and one file', () => {
    expect(removalWords(lato, { files: 1, bytes: 0.6 * MB, open_documents: 1 }, true, t)).toEqual([
      'Lato will no longer be on this server.',
      '1 document open now asks for Lato: it will show a stand-in instead and offer Get again.',
      'Its text is not changed.',
    ])
    expect(removalDeleted({ files: 1, bytes: 0.6 * MB, open_documents: 1 }, t)).toBe(
      "Deleted from the server's disk: 1 font file (0.6 MB) and their copies for browsers.",
    )
  })

  it('offers no Get again for a collection not got, or while getting is off', () => {
    const preview = { files: 4, bytes: 3 * MB, open_documents: 3 }
    expect(removalWords(house, preview, true, t)).toEqual([
      'Hausschrift Sans and Hausschrift Serif will no longer be on this server.',
      '3 documents open now ask for Hausschrift Sans and Hausschrift Serif: they will show a stand-in instead.',
      'Their text is not changed.',
    ])
    expect(removalWords(lato, preview, false, t)[1]).toBe('3 documents open now ask for Lato: they will show a stand-in instead.')
  })

  it('says so when no document open now asks for its fonts', () => {
    expect(removalWords(lato, { files: 2, bytes: MB, open_documents: 0 }, true, t)).toEqual([
      'Lato will no longer be on this server.',
      'No document open now asks for its fonts.',
    ])
  })
})

describe('the admin API for getting fonts', () => {
  it('changes the switch and the limit, and asks what a removal deletes, by the collection id', async () => {
    const seen: string[] = []
    const api = createAdminApi((async (url: string, init?: RequestInit) => {
      seen.push(`${init?.method} ${String(url)} ${String(init?.body ?? '')}`)
      return { status: 200, ok: true, json: async () => ({}) } as Response
    }) as typeof fetch)
    await api.changeGetting('t', { on: false })
    await api.changeGetting('t', { limit: 500 * MB })
    await api.fontCollectionRemoval('t', 'lato/x')
    expect(seen).toEqual([
      'PATCH /api/admin/fonts/getting {"on":false}',
      `PATCH /api/admin/fonts/getting {"limit":${500 * MB}}`,
      'GET /api/admin/fonts/collections/lato%2Fx/removal ',
    ])
  })
})

describe('a removal whose counts changed while the server waited (edge case 22)', () => {
  it('takes the new counts from the refusal, and nothing from another one', () => {
    expect(changedRemoval({ detail: 'look again', removal: { files: 2, bytes: 10, open_documents: 1 } })).toEqual({ files: 2, bytes: 10, open_documents: 1 })
    expect(changedRemoval({ detail: 'no such collection' })).toBeNull()
    expect(changedRemoval(null)).toBeNull()
    expect(changedRemoval({ removal: { files: '2', bytes: 10, open_documents: 1 } })).toBeNull()
  })
})
