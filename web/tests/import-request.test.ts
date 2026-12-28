// A file on its way into a new document (D3254): the first line is read while the request goes on.
import { describe, expect, it } from 'vitest'
import { sendForImport } from '~/lib/import-request'
import { toldOf } from './support/import-request'

/** The browser's request, as far as `sendForImport` uses it. */
class FakeXhr {
  method = ''
  url = ''
  headers: Record<string, string> = {}
  body: unknown = null
  status = 0
  readyState = 1
  responseText = ''
  upload: { onprogress: ((e: { loaded: number; total: number; lengthComputable: boolean }) => void) | null } = { onprogress: null }
  onprogress: (() => void) | null = null
  onload: (() => void) | null = null
  onerror: (() => void) | null = null
  onabort: (() => void) | null = null
  open(method: string, url: string) {
    ;[this.method, this.url] = [method, url]
  }
  setRequestHeader(name: string, value: string) {
    this.headers[name] = value
  }
  send(body: unknown) {
    this.body = body
  }
  abort() {
    ;[this.readyState, this.status] = [4, 0]
    this.onabort?.()
  }
  /** More of the answer comes. */
  says(text: string, status = 200) {
    ;[this.status, this.readyState] = [status, 3]
    this.responseText += text
    this.onprogress?.()
  }
  ends() {
    this.readyState = 4
    this.onload?.()
  }
  breaks() {
    ;[this.readyState, this.status] = [4, 0]
    this.onerror?.()
  }
}

function sent(name = 'Report.docx') {
  const xhr = new FakeXhr()
  const file = new File(['PK'], name)
  const seen: number[] = []
  const request = sendForImport('http://h', file, (fraction) => seen.push(fraction), () => xhr as unknown as XMLHttpRequest)
  return { xhr, file, seen, request }
}

describe('sending a file for import', () => {
  it('sends the bytes, with the name percent-encoded, and tells how far it is', () => {
    const { xhr, file, seen } = sent('Bücher 2026.docx')
    expect([xhr.method, xhr.url, xhr.headers['x-claudia-name']]).toEqual(['POST', 'http://h/api/imports', 'B%C3%BCcher%202026.docx'])
    expect(xhr.body).toBe(file)
    xhr.upload.onprogress?.({ loaded: 1, total: 4, lengthComputable: true })
    xhr.upload.onprogress?.({ loaded: 1, total: 0, lengthComputable: false })
    expect(seen).toEqual([0.25])
  })

  it('sends a file whose name has half a character', () => {
    expect(sent('a\uD800.docx').xhr.headers['x-claudia-name']).toBe('a%EF%BF%BD.docx')
  })

  it('reads the first line while the answer stays open, also when it comes in parts', async () => {
    const { xhr, request } = sent()
    const line = JSON.stringify(toldOf())
    expect(request.isHeld()).toBe(false)
    xhr.says(line.slice(0, 20))
    xhr.says(line.slice(20))
    xhr.says('\n')
    expect(await request.answer).toEqual({ held: toldOf() })
    expect(request.isHeld()).toBe(true)
  })

  it('knows that the file is not held any more once the answer ends, however it does', async () => {
    for (const end of [(xhr: FakeXhr) => { xhr.says('{"ended":"expired"}\n'); xhr.ends() }, (xhr: FakeXhr) => { xhr.breaks() }, (xhr: FakeXhr) => { xhr.abort() }]) {
      const { xhr, request } = sent()
      xhr.says(`${JSON.stringify(toldOf())}\n`)
      end(xhr)
      expect(await request.answer).toEqual({ held: toldOf() })
      expect(request.isHeld()).toBe(false)
    }
  })

  it('says why a file is refused, and that something else went wrong', async () => {
    const refusal = async (status: number, body: string) => {
      const { xhr, request } = sent()
      xhr.says(body, status)
      xhr.ends()
      return request.answer
    }
    expect(await refusal(422, '{"error":"damaged"}')).toEqual({ refused: { error: 'damaged' } })
    expect(await refusal(413, '{"error":"file_too_large","most_bytes":5}')).toEqual({ refused: { error: 'file_too_large', most_bytes: 5 } })
    expect(await refusal(503, '')).toEqual({ refused: { error: 'interrupted' } })
    for (const [status, body] of [[500, ''], [404, '<html>'], [422, 'null'], [200, '{"no":"token"}\n']] as const) {
      expect(await refusal(status, body)).toEqual({ refused: { error: 'failed' } })
    }
  })

  it('says when claudia or the file is gone, and when it was given up', async () => {
    const lost = sent()
    lost.xhr.breaks()
    expect(await lost.request.answer).toEqual({ refused: { error: 'interrupted' } })
    const given = sent()
    given.request.abort()
    expect(await given.request.answer).toEqual({ cancelled: true })
  })
})
