---
id: D3244
title: "A type of a file library is declared once, with declarative macros"
status: current
applies-to: all
date: 2026-12-27
round: "E18.10 Import, export, printing: the package crate (Taiga #1233)"
supersedes: []
superseded-by: []
---

# D3244 · A type of a file library is declared once, with declarative macros

A file library says once what an element holds, and gets its reader, its writer and its `Unread` from that (D3242). It
does so with three macros of `claudia-office-package`: `xml_type!` for an element, `xml_choice!` for children of
different kinds in one list, `xml_value!` for the words of an attribute.

- **The name of an element belongs to the field, not to the type.** `<w:b>` and `<w:i>` share one type.
- **Every field has a kind**: `attribute`, `child`, `children`, `ordered`, `text`. A wrong kind does not compile.
- **Nobody can leave out `unread`.** The macro adds it: a field of every type, a variant of every list. In a list,
  something unknown stays in its place among its siblings, so its words can come in there.
- **A second child where one is declared, and a value the type does not know, are unread too.** A value may be declared
  with several spellings, of which the first is written.
- **The words inside something unknown are read with the format's own types** (`XmlReader::inside`). There is no "all
  the text in it": a Word field's code and deleted words are characters too, and only the Word library knows them.
- **A format's namespaces stand in one table**, each with all its URIs. Strict OOXML is one URI more.

The macros only walk through the fields. What each kind of field does is an ordinary function with its tests.

**Notes.** Rejected: a derive crate. Its errors point at the exact field and `rustfmt` formats its types, but it would be a
seventh library to publish, with `syn` in every build, and the macros need no trick: 40 fields are no problem, and no
recursion is involved. Rejected: a reader written by hand for each type, as in the Python core, which is how losses
went unnoticed. The price: `rustfmt` leaves declarations alone, a namespace has to be a plain name in scope
(`W`, not `ooxml::W`), and moving to a derive later would rewrite every declaration.

Can be added without breaking a user: one choice among several children beside named ones (a fill in DrawingML),
attributes that must be there, a hook for `mc:AlternateContent`, which can be declared as a type where it occurs.

Second opinion (Fable), which compiled the macros in question: agreed with macros and with names at the field, asked for
several spellings and for the end of "all the text in it".

Agreed by the owner on 2026-12-27.
