// Add font… and Add to server… (E3.13 slice k, specs/fonts/fonts-add-and-move.feature, fonts-9-add-font.svg): what the
// check says of each file, what may be added where, where it goes when nobody chose, when the administrator's sign-in
// is asked, and the licence note a font gets on the server.
import { describe, expect, it } from 'vitest'
import {
  addable,
  canSignInHere,
  checkVerdict,
  defaultDestination,
  fileDescription,
  keptSize,
  licenceNote,
  localCheck,
  serverRefusal,
  stylesNotChosen,
  type FontFileCheck,
} from '../app/lib/add-font'

function line(name: string, more: Partial<FontFileCheck> = {}): FontFileCheck {
  return {
    sha256: name,
    name,
    size: 900 * 1024,
    family: 'Segoe UI',
    style: 'Regular',
    weight: 400,
    italic: false,
    outlines: 'truetype',
    axes: [],
    problem: null,
    server_problem: null,
    may_go_to: ['document', 'server'],
    ...more,
  }
}

const REGULAR = line('SegoeUI.ttf')
const BOLD = line('SegoeUI-Bold.ttf', { style: 'Bold', weight: 700 })
const LIGHT = line('SegoeUI-Light.ttf', { style: 'Light', problem: 'forbids-embedding', may_go_to: [] })
const ARIAL = line('Arial.ttf', { family: 'Arial', problem: 'other-family', may_go_to: [] })
const FULL = line('SegoeUI-Semibold.ttf', { style: 'Semibold', problem: 'document-full', may_go_to: ['server'] })
/** What a server limits its documents to (it sends them; not the shipped ones, so a hard-coded number shows). */
const LIMITS = { font: 4 * 1024 * 1024, document: 16 * 1024 * 1024 }
const verdict = (l: FontFileCheck, family: string) => checkVerdict(l, family, LIMITS)

describe('the check, one line per file', () => {
  it('says the family, the style, the kind of outlines and the size', () => {
    expect(fileDescription(REGULAR)).toBe('Segoe UI · Regular · TrueType · 0.9 MB')
    expect(fileDescription(line('SegoeUI-Black.otf', { style: 'Black', outlines: 'cff', size: 1.4 * 1024 * 1024 }))).toBe(
      'Segoe UI · Black · OpenType (CFF) · 1.4 MB',
    )
    expect(fileDescription(line('broken.ttf', { family: null, style: null, outlines: null, problem: 'unreadable', size: 2048 }))).toBe('0.1 MB')
  })

  it('says whether it may be kept, in words only (owner, 2026-12-01)', () => {
    expect(verdict(REGULAR, 'Segoe UI')).toEqual({ ok: true, words: '✓ may be kept', why: '', note: '' })
  })

  it('accepts a font with CFF outlines and says, as a note and not as a refusal, that print uses a stand-in for it (owner, 2026-11-30; UX-107)', () => {
    expect(verdict({ ...REGULAR, outlines: 'cff' }, 'Segoe UI')).toEqual({
      ok: true,
      words: '✓ may be kept',
      why: '',
      note: 'Shown on screen; printed in a stand-in until Claudia can print this kind of font', // a line of its own: capitalised (D1056)
    })
  })

  it('names a file it refuses with its reason in words, and the way on', () => {
    expect(verdict(LIGHT, 'Segoe UI').words).toBe('✗ forbids being embedded')
    expect(verdict(LIGHT, 'Segoe UI').why).toBe('Its maker forbids putting it into documents, so neither this document nor the server can use it. Segoe UI stays as it is.')
    const arial = verdict(ARIAL, 'Segoe UI')
    expect(arial.words).toBe('✗ is Arial, not Segoe UI')
    expect(arial.why).toBe('This line asks for Segoe UI. To use Arial for it, choose Replace… instead; that changes the font of the styles that ask for Segoe UI.')
    expect(verdict(line('a.ttf', { problem: 'preview-and-print' }), 'Segoe UI')).toEqual({
      ok: false,
      words: '✗ may only be shown and printed',
      why: 'Its licence allows preview and print only, so neither this document nor the server can use it. Segoe UI stays as it is.',
      note: '',
    })
    expect(verdict(line('a.ttf', { problem: 'unreadable' }), 'Segoe UI').words).toBe('✗ could not be read')
    expect(verdict(line('a.ttf', { problem: 'too-large' }), 'Segoe UI').words).toBe('✗ too large to keep')
  })

  it('says of a font the document has no room for that it can still go to the server', () => {
    expect(verdict(FULL, 'Segoe UI')).toEqual({ ok: false, words: '✗ the document keeps 16 MB of fonts already', why: 'It can still be added to the server.', note: '' })
  })

  it('refuses a file over the server’s limit before it is sent', () => {
    expect(localCheck('Huge.ttf', 5 * 1024 * 1024, LIMITS)).toMatchObject({ name: 'Huge.ttf', problem: 'too-large', family: null, may_go_to: [] })
    expect(localCheck('Fine.ttf', 4 * 1024 * 1024, LIMITS)).toBeNull()
  })
})

describe('the styles of the family that were not chosen (a note, nothing is refused)', () => {
  const ITALIC = line('SegoeUI-Italic.ttf', { style: 'Italic', italic: true })
  const BOLD_ITALIC = line('SegoeUI-BoldItalic.ttf', { style: 'Bold Italic', weight: 700, italic: true })
  const wght = { tag: 'wght', min: 100, default: 400, max: 900 }

  it('names the plain, bold and italic styles no chosen file is', () => {
    expect(stylesNotChosen([REGULAR])).toBe('Bold, Italic, and Bold Italic not chosen')
    expect(stylesNotChosen([REGULAR, ITALIC])).toBe('Bold and Bold Italic not chosen')
    expect(stylesNotChosen([REGULAR, BOLD, ITALIC, BOLD_ITALIC])).toBeNull()
  })

  it('counts a variable file for every weight it covers', () => {
    const upright = line('SegoeUI[wght].ttf', { style: 'Regular', axes: [wght] })
    const slanted = line('SegoeUI-Italic[wght].ttf', { style: 'Italic', italic: true, axes: [wght] })
    expect(stylesNotChosen([upright])).toBe('Italic and Bold Italic not chosen')
    expect(stylesNotChosen([upright, slanted])).toBeNull()
  })

  it('does not count a file that cannot be added, and says nothing before one can', () => {
    expect(stylesNotChosen([REGULAR, LIGHT, ARIAL])).toBe('Bold, Italic, and Bold Italic not chosen')
    expect(stylesNotChosen([LIGHT])).toBeNull()
    expect(stylesNotChosen([])).toBeNull()
  })
})

describe('what is added, and where', () => {
  it('sends where the server says each file may go, and nothing else', () => {
    const odd = line('Odd.ttf', { problem: null, may_go_to: ['server'] })
    expect(addable([odd], 'document')).toEqual([])
    expect(addable([odd], 'server')).toEqual(['Odd.ttf'])
  })

  it('adds to the document only the files that may be kept, all or nothing being said per file', () => {
    expect(addable([REGULAR, BOLD, LIGHT, ARIAL], 'document')).toEqual(['SegoeUI.ttf', 'SegoeUI-Bold.ttf'])
    expect(addable([LIGHT, ARIAL], 'document')).toEqual([])
  })

  it('gives the server a font the document has no room for', () => {
    expect(addable([REGULAR, FULL], 'document')).toEqual(['SegoeUI.ttf'])
    expect(addable([REGULAR, FULL], 'server')).toEqual(['SegoeUI.ttf', 'SegoeUI-Semibold.ttf'])
  })

  it('says what the document would keep', () => {
    expect(keptSize([REGULAR, BOLD, LIGHT])).toBe('1.8 MB')
  })
})

describe('the administrator, never assumed', () => {
  it('goes only to this document when this tab has no sign-in, and to the server when it has one', () => {
    expect(defaultDestination(false)).toBe('document')
    expect(defaultDestination(true)).toBe('server')
  })

  it('signs in from this page only to the server the page came from', () => {
    expect(canSignInHere('', 'studio.example:8000')).toBe(true)
    expect(canSignInHere('studio.example:8000', 'studio.example:8000')).toBe(true)
    expect(canSignInHere('other.example', 'studio.example:8000')).toBe(false)
  })
})

describe('the licence a font gets on the server', () => {
  it('says the file a font came with, or the document a person added it to', () => {
    expect(licenceNote('report.docx', 'report')).toBe('Embedded in report.docx; licence not stated')
    expect(licenceNote(null, 'report')).toBe('Added to the document “report”; licence not stated')
  })
})

describe('a font that comes with Windows or Office (D1806, CODE-148)', () => {
  const CALIBRI = line('calibri.ttf', { family: 'Calibri', server_problem: 'comes-with-windows', may_go_to: ['document'] })
  const CLONE = line('Calibri-Clone.ttf', { family: 'Calibri' })

  it('says why the server cannot be chosen', () => {
    expect(serverRefusal([CALIBRI], 'Calibri')).toBe(
      'Calibri comes with Windows or Office; its licence lets it travel inside a document, not onto a server.',
    )
  })

  it('says nothing while a file may still go to the server, or before any file is chosen', () => {
    expect(serverRefusal([CALIBRI, CLONE], 'Calibri')).toBeNull()
    expect(serverRefusal([], 'Calibri')).toBeNull()
    expect(serverRefusal([REGULAR], 'Segoe UI')).toBeNull()
  })

  it('may still be kept in the document', () => {
    expect(checkVerdict(CALIBRI, 'Calibri', LIMITS).words).toBe('✓ may be kept')
    expect(addable([CALIBRI], 'document')).toEqual(['calibri.ttf'])
    expect(addable([CALIBRI], 'server')).toEqual([])
  })
})
