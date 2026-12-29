// The name an exported file is saved under, "A name that a file can't have" (word-export.feature). The rules are those of a
// document's own file (D3221, `file_names.rs`), so that "Costs 1-2- draft.docx" lies beside "Costs 1-2- draft.claudia".
import { describe, expect, it } from 'vitest'
import { fileNameOf } from '~/lib/file-name'

describe('the name of an exported file', () => {
  it('[must not break: E18.10] is the document’s, as close as Windows, macOS and Linux allow', () => {
    for (const [name, fileName] of [
      ['Report', 'Report.docx'],
      ['Costs 1/2: draft?', 'Costs 1-2- draft-.docx'],
      ['Grüße an Žofie 你好 🙂', 'Grüße an Žofie 你好 🙂.docx'],
      ['v1.2', 'v1.2.docx'],
      ['a/b\\c:d*e?f"g<h>i|j\tk\0l\u0085m', 'a-b-c-d-e-f-g-h-i-j-k-l-m.docx'],
      ['  .hidden. ', 'hidden.docx'],
      ['../../etc/passwd', '-..-etc-passwd.docx'],
      ['', 'Untitled.docx'],
      [' .. ', 'Untitled.docx'],
      ['con', '_con.docx'],
      ['NUL.txt', '_NUL.txt.docx'],
      ['Aux .x', '_Aux .x.docx'],
      ['Com1', '_Com1.docx'],
      ['lpt³', '_lpt³.docx'],
      ['CONIN$', '_CONIN$.docx'],
      ['COM', 'COM.docx'],
      ['com10', 'com10.docx'],
      ['Console', 'Console.docx'],
      ['half \uD800', 'half \uFFFD.docx'],
    ] as const) {
      expect(fileNameOf(name, 'docx'), JSON.stringify(name)).toBe(fileName)
    }
  })

  it('does not say the ending twice', () => {
    expect(fileNameOf('Report.DOCX', 'docx')).toBe('Report.docx')
    expect(fileNameOf('.docx', 'docx')).toBe('docx.docx')
  })

  it('is cut between characters when it is very long, in bytes, as Linux counts', () => {
    expect(fileNameOf('a'.repeat(500), 'docx')).toBe(`${'a'.repeat(110)}.docx`)
    expect(fileNameOf('語'.repeat(50), 'md')).toBe(`${'語'.repeat(36)}.md`)
    expect(fileNameOf('🙂'.repeat(50), 'md')).toBe(`${'🙂'.repeat(27)}.md`)
    expect(fileNameOf(`${'a'.repeat(109)} b`, 'docx')).toBe(`${'a'.repeat(109)}.docx`)
  })
})
