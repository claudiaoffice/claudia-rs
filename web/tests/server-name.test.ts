// The server's own name (D1060): Server settings asks for it while it has none, because a document's history names the
// server by it ("Segoe UI was added to Studio server") and says "this server" without one, never an account's name.
import { describe, expect, it } from 'vitest'
import { createAdminApi } from '~/lib/admin-api'
import { nameNotice } from '~/lib/server-name'

describe('nameNotice', () => {
  it('asks to name a server that has no name, and says what the history says meanwhile', () => {
    expect(nameNotice(null)).toBe('This server has no name yet. A document’s history calls it “this server” until an administrator names it.')
  })

  it('says nothing once the server has a name', () => {
    expect(nameNotice('Studio server')).toBeNull()
  })
})

describe('adminApi.setServerName', () => {
  it('puts the name to the settings with the sign-in', async () => {
    const seen: string[] = []
    const fetchImpl = (async (url: string, init?: RequestInit) => {
      seen.push(`${init?.method} ${url} ${init?.body} ${(init?.headers as Record<string, string>).authorization}`)
      return { status: 200, ok: true, json: async () => ({ name: 'Studio server' }) } as Response
    }) as typeof fetch
    expect(await createAdminApi(fetchImpl).setServerName('t', 'Studio server')).toEqual({ name: 'Studio server' })
    expect(seen).toEqual(['PUT /api/admin/settings/name {"name":"Studio server"} Bearer t'])
  })
})
