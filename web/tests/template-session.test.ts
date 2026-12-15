// What a presentation's session does about templates (E10.4, E10.22, D1539, D1540): Change theme, Change template and
// the count of what the latter would do, and Save as template.
import { describe, expect, it } from 'vitest'
import { ProtocolError } from '~/lib/protocol'
import { SlideSession } from '~/lib/slide-session'
import { FakeServer } from './support/fake-server'

const STYLE = { id: 'body-text', name: 'Body text', purpose: '', based_on: null, to_name: false, kind: 'paragraph', css: {}, computed: {}, resolved: { color: '#1f1a33' } }
const PREVIEW = { styles_changed: 9, styles_added: 0, styles_kept: 2, colours_changed: 1, colours_added: 0, layouts_matched: 5, layouts_added: 1, layouts_kept: 1, slides_reframed: 11, slides_unchanged: 6 }
const SAVED = { format: 'claudia-template', filename: 'talk.claudia-export.zip', content_type: 'application/zip', data: 'UEs=', parts: ['content'] }

// E11.6 (debt review 2026-12-06, Q7): this used a link of its own, which no protocol description held to account: a
// renamed method or parameter would have passed here. It uses the shared fake server now, which refuses both.
async function opened(extra: Record<string, (params: any) => any> = {}, role = 'owner') {
  const link = new FakeServer('creates', { welcome: { doc: 'talk', revision: 'main:0' }, handlers: { styles: () => [STYLE], ...extra } })
  const session = new SlideSession(() => link, { retryDelays: [1] })
  await session.open()
  session.state.me.role = role
  return { link, session }
}

describe('Change theme and Change template', () => {
  it('send the chosen template with the revision the person sees, and say whether anything changed', async () => {
    const { link, session } = await opened({ change_theme: () => ({ changed: true, revision: 'main:1' }) })
    await expect(session.changeTheme('conference-talk')).resolves.toEqual({ changed: true })
    expect(link.sent('change_theme')).toEqual([{ template: 'conference-talk', base: 'main:0' }])
    session.close()
  })

  it('change the template the same way', async () => {
    const { link, session } = await opened({ change_template: () => ({ changed: true, revision: 'main:1' }) })
    await expect(session.changeTemplate('basic')).resolves.toEqual({ changed: true })
    expect(link.sent('change_template')).toEqual([{ template: 'basic', base: 'main:0' }])
    session.close()
  })

  it('are refused before anything is sent to someone who may only look', async () => {
    const { link, session } = await opened({ change_theme: () => ({ changed: true, revision: 'main:1' }) }, 'viewer')
    await expect(session.changeTheme('basic')).resolves.toBe(false)
    expect(link.sent('change_theme')).toEqual([])
    session.close()
  })
})

describe('the count of what Change template would do', () => {
  it('asks the server and does not change the document', async () => {
    const { link, session } = await opened({ template_change_preview: () => PREVIEW })
    await expect(session.templateChangePreview('conference-talk')).resolves.toEqual(PREVIEW)
    expect(link.sent('template_change_preview')).toEqual([{ template: 'conference-talk' }])
    session.close()
  })

  it('is false, after telling the person, when the server has no such template', async () => {
    const { session } = await opened({
      template_change_preview: () => {
        throw new ProtocolError('command_error', 'there is no template')
      },
    })
    await expect(session.templateChangePreview('nothing')).resolves.toBe(false)
    expect(session.state.notice?.text).toBe('there is no template')
    session.close()
  })
})

describe('Save as template', () => {
  it('sends the note and answers the file', async () => {
    const { link, session } = await opened({ save_as_template: () => SAVED })
    await expect(session.saveAsTemplate({ name: 'Talk', purpose: 'Talks', language: 'en' })).resolves.toEqual(SAVED)
    expect(link.sent('save_as_template')).toEqual([{ name: 'Talk', purpose: 'Talks', language: 'en' }])
    session.close()
  })
})
