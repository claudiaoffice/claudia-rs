---
id: D3283
title: "What a person reads about an OpenDocument text before it is imported"
status: current
applies-to: composes
date: 2026-12-29
round: "E18.10 Import, export, printing: the mapping of OpenDocument texts (Taiga #1234)"
supersedes: []
superseded-by: []
---

# D3283 · What a person reads about an OpenDocument text before it is imported

What D3252 says of a Word file holds for an OpenDocument text: the same kinds of losses, in the same words. This is what each thing in
such a file is. The table of names is `odt/meanings.rs` in `claudia-composes-office`; what `claudia-odf` knows by itself is asked for field
by field beside it.

**One kind is new:** *earlier versions*, gone, each counted. LibreOffice keeps them inside the file (File > Versions). They are whole texts,
which Word has nothing like, and what somebody took out since stands in them.

| In the file | Is |
| --- | --- |
| Paragraphs, lists, sections, the cells of tables | words, in their order |
| Headings, lists, named styles, a look of its own | the look of the words. The style that programs give each note is none |
| Words between the marks of a deletion, and all that the list of changes keeps | nowhere; the change is counted at its mark |
| What somebody wrote *about* a change | a comment, gone |
| A header or a footer | gone if it shows something. One that is switched off is none, as nobody sees it |
| Breaks before or after paragraphs and tables, columns, wide pages, borders, backgrounds, line numbers | the layout of the pages |
| Date, page number, cross-reference, index, words of a linked file | text that updates itself |
| A field that the file calls fixed | no loss: it changes no more, and its words are in the text |
| A variable that is set, or a value that a field hides | harmless, as Word's `SET` |
| Fields that ask for words, lists to choose from, places to fill in, a macro to click on | a form field; its words come in |
| Fields drawn over the text | what somebody typed, chose or ticked comes in (☒, ☐), with the words beside it. Empty ones, buttons and passwords are gone |
| Hidden words, sections, rows, columns, cells under a larger one | come in and can be read, and the report says so |
| Rows and cells that stand for many | as often as they are shown |
| A box or a shape with words | a text box. Without words a drawing, unless a table stands in it |
| The writer's own sign of a note | in the text, and before the note, as in a Word file |
| Signs of Wingdings and Symbol | read as what they show, by the font that the style names |

**Harmless** are settings, what the file says about itself, its small picture, lists of variables, names and marks nobody sees, unused fonts.
A part, an element or an attribute that is in no table is "something claudia doesn't know".

**What a person sees.** Ben sends `Letter.odt`, in which he kept two earlier versions and tracked one change. Ana reads that 2 earlier versions won't
come along, and that the text comes in as if the change were accepted. In the document and its history there is nothing of what he took out.

**Notes.** Words that the mapping adds itself (a tick, what a hidden field holds) go the same way as all others, so that a deletion takes them out too.
Tried with 274 texts that LibreOffice saved in both formats: none has something unknown. Rejected: a kind for each thing that only
OpenDocument has, as codes are kept in documents for ever (D3247). Rejected: words of hidden sections staying out, since dropping words is worse
than showing them (D3252). Second opinion (Fable): asked for one way for all words, for changes to be counted at their marks and not by the list, and
for empty rows that stand for millions to end at once.

Agreed by the owner on 2026-12-29.
