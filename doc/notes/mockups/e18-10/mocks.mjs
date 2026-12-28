// The mocks of E18.10's loss report (Taiga #995): what a person sees before an import (#1233, #1234, #1236, #1237), later in
// the history (#1238), and before an export (#1235). build.mjs draws them.
const W = 460
const board = (cap, note, body, w = W) => ({ cap, note, body, w })
const gone = (what, why) => ['loss', 'gone', what, why]
const changed = (what, why) => ['loss', 'changed', what, why]
const make = [['fields', ['Name', 'Report']], ['fields', ['Your name', 'Ana'], ['Password', '••••••••••']]]
const seen = (file) => ['small', `Everyone on this document will see that it came from ${file}.`]
const cannot = (says, then) => [['title', 'This file can’t be imported'], ['p', says], ['lead', then], ['small', 'No document was made.'], ['buttons', 'Choose another file…', 'Cancel']]

export const mocks = [
  {
    name: '1-import',
    title: 'Mock 1 · Import: what won’t come along',
    about: 'File ▸ Import from Disk · tasks #1233, #1234, #1236, #1237, #1238 · nothing is made before Import is pressed',
    rows: [
      [
        board('A · Two footnotes', 'The report is part of the dialog that asks for the name, so there is no second question. “Keep the file inside” is gone.', [
          ['title', 'Import a file'], ['file', 'Report.docx', 'Word · 48 kB'],
          ['lead', 'claudia makes a text of it. Your file stays as it is.'], ...make,
          ['head', 'Comes along changed'],
          changed('Footnotes (2)', 'Their words come in as plain paragraphs at the end of the text.'),
          ['small', 'Everything else comes along.'], seen('Report.docx'), ['buttons', 'Import', 'Cancel'],
        ]),
        board('B · A file with a lot in it', 'What is gone comes first, then what is changed. One line for each kind, with how many. The words are never those of the file format.', [
          ['title', 'Import a file'], ['file', 'Application.docx', 'Word · 1.2 MB'],
          ['lead', 'claudia makes a text of it. Your file stays as it is.'], ['fields', ['Name', 'Application']], make[1],
          ['head', 'Won’t come along'],
          gone('Comments (3)', 'What they say won’t be in the document.'),
          gone('Header and footer', 'The lines on top and at the bottom of every page.'),
          gone('Macros', 'claudia doesn’t take programs from a file.'),
          ['head', 'Comes along changed'],
          changed('The look of the words', 'Bold words, headings and lists come in as plain paragraphs.'),
          changed('Tracked changes (4)', 'The text comes in as if all were accepted.'),
          changed('Table', 'Its words come in as plain text, row by row.'),
          changed('Form fields (2)', 'Their words come in as plain text.'),
          changed('Text box', 'Its words come in after the paragraph it belongs to.'),
          ['small', 'Everything else comes along.'], seen('Application.docx'), ['buttons', 'Import', 'Cancel'],
        ]),
        board('C · Nothing is lost', 'The same dialog with one calm line, and no question more. OpenDocument looks the same as Word everywhere.', [
          ['title', 'Import a file'], ['file', 'Letter.odt', 'OpenDocument · 12 kB'],
          ['lead', 'claudia makes a text of it. Your file stays as it is.'], ['fields', ['Name', 'Letter']], make[1],
          ['ok', 'Everything in this file comes along.'], seen('Letter.odt'), ['buttons', 'Import', 'Cancel'],
        ]),
      ],
      [
        board('D · A password', 'Says what is wrong and what helps.', cannot('**Report.docx** is protected with a password, and claudia can’t open it.', 'Save it without the password in the program it comes from, then import it again.'), 340),
        board('E · Damaged', '', cannot('**Report.docx** is damaged, and claudia can’t read it.', 'If another program still opens it, save it there under a new name and import that file.'), 340),
        board('F · Far too large', '', cannot('**Archive.docx** has more text than claudia can import at once.', 'Split it into smaller files in the program it comes from.'), 340),
        board('G · Something else', '', cannot('**Holiday.docx** is not a Word file. It is a picture with another name.', 'claudia imports Word and OpenDocument texts here.'), 340),
      ],
      [
        board('H · Weeks later, in the history', 'Ben sees where the document came from. The entry has no Undo.', [
          ['title', 'History'],
          ['plain', '**Ben** typed in 2 paragraphs', 'today, 9:12'],
          ['entry', '**Ana** imported Report.docx', '27 December 2026, 14:03', 'What didn’t come along as it was ▾'],
          changed('Footnotes (2)', 'Their words came in as plain paragraphs at the end of the text.'),
          ['small', 'Everything else came along.'],
        ], 380),
      ],
    ],
  },
  {
    name: '2-export',
    title: 'Mock 2 · Export: what the file can’t hold',
    about: 'File ▸ Export… · task #1235 · today the list comes after the file is saved; here it comes before',
    rows: [
      [
        board('A · Choosing', 'History, chat and who wrote what are never in such a file. That is said here once, so it isn’t a loss that asks every time.', [
          ['title', 'Export this document'],
          ['lead', 'This saves the text of **Report** as it is now. The history, the chat and who wrote what stay in claudia.'],
          ['fields', ['Save as', 'Word (.docx)', true]], ['buttons', 'Export', 'Cancel'],
        ]),
        board('B · The file can’t hold everything', 'After Export, before anything is saved. Cancel leaves no file. Other format goes back to A.', [
          ['title', 'Export this document'], ['file', 'Report.docx', 'Word · not saved yet'],
          ['head', 'Won’t be in the file'],
          gone('Open proposals (2)', 'Accept or reject them first to have the words you want in the file.'),
          gone('Remark', 'A remark proposes no change, so there is nothing to write.'),
          ['head', 'Will be changed in the file'],
          changed('References (3)', 'They are written as what they read now, and no longer follow what they point at.'),
          ['small', 'Everything else is in the file.'], ['buttons', 'Save', 'Other format…', 'Cancel'],
        ]),
        board('C · Saved', 'Comes at once after Export if nothing is lost, else after Save, without the green line.', [
          ['title', 'Export this document'], ['file', 'Report.docx', 'Word · 48 kB'],
          ['p', 'Saved.'], ['ok', 'Everything in the text is in the file.'], ['buttons', 'Done'],
        ]),
      ],
    ],
  },
]
