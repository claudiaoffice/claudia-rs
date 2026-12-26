<goal of this file>
Build shared notions and contexts
</goal of this file>

<rules>
- get approval from the owner for any new context or notion you put in here.
- same for any change to this file.
</rules>

<format of this file>
Entries follow this format:

# {Context name}

{one or two sentence description of what this context is and why it exists}

## Language

**Notion 1**
{a one or two sentence description of the term}
_avoid_: put here other words that one might use for the same thing, and that could lead to confusion

**Notion 2**
{description}
_avoid_: 

</format of this file>

<start>

# claudia

The shared language of the claudia office suite: what people work on, who works on it, and how a document's history is kept. Shared by all three apps.

## Language

### Documents

**Document**
The sealed whole that people create, share and open: its content, its history, its chat and its people, belonging to one app. It is one document wherever it is kept, known by its id; every device that works on it does so on a replica of it.
_avoid_: file, container, doc

**App**
One of claudia composes, claudia computes and claudia creates; every document belongs to exactly one app.
_avoid_: module, app type, product

**Page**
One piece of paper a document is laid out on, in page view or when printed, in any app.
_avoid_: sheet

**Sheet**
A grid of cells in a computes document.
_avoid_: worksheet, spreadsheet, tab

**Slide**
A page of objects in a fixed 16:9 frame: in creates one page of the presentation, shown in turn when presenting; in computes a tab beside the sheets.
_avoid_: page, foil, board, chart sheet, chart tab

**Tab**
What a person selects in the strip below a computes document; it shows one holder, a sheet or a slide.
_avoid_: sheet tab, page

**File format**
The kind of file a document is imported from or downloaded as: claudia's own, OpenDocument or MS Office.
_avoid_: format (on its own), file type

### Devices and relays

**Device**
A running claudia core with the replicas it keeps, in a desktop client or in a relay. A device can connect to any other device by its address, to several at once, and they pass each other the steps of their documents, whoever wrote them; that is also one way to get a first replica, besides a claudia file.
_avoid_: client, computer, machine, node

**Peer**
Another device, as one device sees it: the devices it connects to and passes steps with. Every device is a peer of every other; none counts for more. A peer is a device, never a person: people are members and authors.
_avoid_: node, client, remote

**Desktop client**
claudia as a program on a desktop computer: a device together with its screens.
_avoid_: app (an app is composes, computes or creates), desktop app, shell

**Web client**
claudia's screens in a browser, served by the person's own device. It keeps nothing of its own and works on that device's replicas.
_avoid_: web app, browser version, frontend

**Replica**
The whole of one document as one device keeps it: its content, all its history and branches, and its chat. No replica counts for more than another; until they meet, two replicas of one document may differ, and when they meet they come to agree.
_avoid_: copy, working copy, clone, instance

**Relay**
A device without screens for working on documents, on a NAS for example, looked after by an administrator. It keeps replicas for others to get and passes changes on between devices that are not online at the same time. Later it also helps devices find each other by their device ID.
_avoid_: server, host, backend, cloud, hub

**Administrator**
The person who looks after a relay; never a role in a document, and sees that documents exist but not what is in them.
_avoid_: admin, owner

**Setup code**
A short code that a relay without an administrator shows only to someone who can read its own log or files; whoever types it names the relay's first administrator. The relay never sends it out, and it dies once the first administrator is named.
_avoid_: setup password, activation code, token, pin

**Access secret**
A secret a relay asks for before it takes a new document in; it does not open any document, and an administrator sets and removes it.
_avoid_: transfer password, server password, api key, document password

**Reset of the administrators**
Removing all administrators of a relay by starting it in a special way, which only someone with access to the relay's machine can do; documents and settings stay, and new administrators can then be named. It is how access is regained when no administrator can sign in.
_avoid_: reset, factory reset, password reset

### Finding documents

**Working folder**
The one folder on a device where claudia keeps its documents, each as one claudia file; `Documents/Claudia` unless the person sets another. claudia lists and works on only what is in it.
_avoid_: library, data folder (claudia's own hidden folder), workspace, sync folder

**Place**
A device as a person sees it: where replicas of documents are kept. Her own device is **this place**; every other device hers has connected to, a relay too, is a place she knows by a name she can change. One document can be in several places, with a replica in each. A claudia file outside a device's working folder is not in a place.
_avoid_: location, library, folder, storage; "This computer" (it did not say whose)

**Mine**
The documents a person has opened before, in any place; kept on her own desktop client, never seen by a relay.
_avoid_: recent, my documents, history

**Collection**
A named group of documents a person makes, from any places; kept on her own desktop client, never seen by a relay. A document may be in several collections.
_avoid_: folder, library, project

**Keyword**
A word on a document's cover that helps find it.
_avoid_: tag, label, category

### People

**User**
One identity in one document's list of people: a name, the password that goes with it, and the keys that password unlocks. A user is a person or the ai; one person may be several users, even in one document.
_avoid_: account, member, participant, identity

**Person**
A human behind one or more users. claudia cannot tell whether two users are the same person.
_avoid_: account, member

**ai**
The one non-human user of a document; it acts within the rights of the user who asked it.
_avoid_: assistant, bot, agent, AI user

**Role**
What a user may do in one document: owner, editor or viewer. The administrator of a relay is not a role.
_avoid_: permission, access level, admin (for owner)

**Hand-over**
An owner offering her ownership to an editor: when the editor accepts with her own password, she becomes the owner and the one who offered becomes an editor, in the same moment.
_avoid_: transfer, assign owner, change owner

**Leave**
To end one's own place in a document, with one's own password: one's key slot and private notes are deleted, and one keeps what one has seen. The last owner cannot leave before a hand-over.
_avoid_: quit, unsubscribe

**Remove**
An owner taking an editor or a viewer out of a document: her key slot and private notes are deleted, and the parts she could read get new keys, so that she cannot read what is written from then on. She keeps her replica and can go on editing it, but it no longer syncs with the others. Lowering someone to viewer gives the steps and the chat new keys in the same way.
_avoid_: kick, revoke, ban

**Presence**
Where each user is in a document right now, shown to the others; it is never stored.
_avoid_: cursor, awareness

**Lock**
A part of a document a user holds for a while, so that nobody else changes it there; every device keeps to it. While she holds it, the others see a preview of what she types, and the history keeps only the result when she lets go. It ends when she lets go or has done nothing there for a while; if her device is gone for good, an owner ends it. A lock is not part of the history.
_avoid_: hold, reservation

**Preview**
What the others see of a part a user holds while her lock lasts: the words as she types them. It is not part of the history; when she lets go, the history keeps only the result.
_avoid_: live copy, draft

**Pending step**
A step that changed a part someone held, made before its author knew of the lock. Nobody else sees it until the lock ends; it then counts as made after the lock, and both users are told it was pending.
_avoid_: waiting step, held step, queued step, blocked step

**Author**
The user who made a step; a step made by accepting a proposal has the accepting person as its author.
_avoid_: writer, creator

### Security

**Sealed**
Readable only by a document's users, with their own keys, wherever the file is. A document is always sealed; only what is exported is not.
_avoid_: encrypted, locked

**Part**
One of the sealed parts of a document (its people, its steps, its chat, its view), each with a key of its own; a viewer can read only the people and the view.
_avoid_: domain, layer

**View**
The text of a document as it is now, without its history or anything deleted. It is what a viewer gets.

**Key slot**
One user's way into a document: opened by her name and password, it holds her own keys for this document. The recovery key and an open invitation have one too.
_avoid_: account, login

**One-time code**
A short code an owner gives to someone she invites. With their name, it lets that person into the document once, to choose their own password.

**Password**
What one person chose for one document; with her name, it unlocks that document. Nobody else, no device or relay, can show it.
_avoid_: account password, credentials

**Unlock**
To give one's name and password, or the recovery key, so that a sealed document opens for oneself, with the rights of one's role.
_avoid_: log in, sign in, authenticate

**Recovery key**
A key shown once, when a document is made or the key is made anew, that unlocks the document as an owner and lets someone who forgot her password choose a new one. Whoever holds it can read the document.
_avoid_: master password, backup key

**Cover**
What can be read of a sealed document without unlocking it: its title, description, keywords, app and times. It is what lets a place list documents.
_avoid_: manifest, metadata, details

**Download**
A sealed copy of a document for one user to keep: an owner or editor gets the whole document, a viewer only the parts her keys open. Every copy holds the key slots of all users.
_avoid_: save as, export

**Export**
A copy of a document that anyone can read, in claudia's open export or another file format. Only an owner may include the history and chat, and every export goes into the exit record.
_avoid_: download, save as

**Exit record**
The sealed list of everything that left a document in a readable form (an export, a print, a PDF): who, when, what and which parts. It is not part of the history, and nothing removes an entry from it.
_avoid_: audit log, export log, history
_German_: Export-Log (the owner's word, 2026-11-24; the English "export log" stays avoided)

**Original**
The file an imported document was made from, kept sealed inside the document if the person chose to keep it.
_avoid_: source file, attachment

**Import**
Making a new document from a file of another program (Word, Excel, PowerPoint, OpenDocument); the person may keep the file as the document's original.
_avoid_: open (a file), convert, upload

**Loss**
Something of a document that a file in another format cannot hold, said to the person when she imports or exports, so that nothing goes silently.
_avoid_: warning, dropped content, lost data

**Scrapbook**
A person's own collection of notes beside a document, sorted into her folders and pinned to spots in the document; what is in it are her private notes.
_avoid_: binder, notebook, parking lot

**Note**
One thing in a person's scrapbook: a text, or an image with an optional text.
_avoid_: item, entry, clipping

**Pin**
A link from a note to a spot in the document: an element, and optionally the words it was pinned to.
_avoid_: place, link

**Private notes**
A person's own notes in a document, kept in her scrapbook. Nobody else can read them, not an owner and not the recovery key; sharing one makes an independent copy, and they are deleted when she leaves the document or is removed from it.
_avoid_: private domain, private part

### History

**Command**
One change to a document's content, of a named kind, that can be undone.
_avoid_: edit, change, operation, action

**History**
All the steps of a document, on all its branches; also called the document history. The chat sits beside it and is not part of it.
_avoid_: log, command log, timeline, versions

**Step**
One command as it happened in a document: which command, which author, on which device and on which branch. Steps are ordered by which steps each came after; the time on a step is for people to read, not for ordering. An undo or a redo is a step too.
_avoid_: entry, record, change, revision

**Branch**
One path through a document's history. Main is the main branch. A restore starts a new branch; so does work done on a device cut off from the others, if they went on as well meanwhile, and a removal that crossed someone else's work. A branch left behind stays and can be switched back to or merged.
_avoid_: line, fork, version

**Restore**
Going back to the document as it was after a step, usually a checkpoint: a new branch starts there, each person switches to it when she chooses, and nothing is lost.
_avoid_: revert, roll back, undo

**Merge**
Taking the steps of one branch into another, which a person does on purpose; it is an edit like any other.
_avoid_: sync, join, combine

**Redaction**
The permanent removal, by an owner, of what past steps or chat messages contained, leaving behind that they happened.
_avoid_: delete, erase, censor, remove

**Signed step**
A step that its author signed with their own PGP key, so that anybody can check who made it without trusting any other device. What is signed is the step's signed statement: its document, place, author, time, kind and a salted digest of its command (D2204).
_avoid_: verified step, certified change

**Signing key**
A person's PGP private key, kept on one device and never passed on; the document keeps its public key (D2201).
_avoid_: signature key, certificate

**Checkpoint**
A named point in a document's history that a person set on purpose and can go back to.
_avoid_: save, version, snapshot

**Chat**
The messages the users of a document write to each other, to everybody or to one user, each placed at the step when it was written.
_avoid_: comments, conversation, messages

### Things

**Thing**
Anything in a document that has a name, unique in that document, by which a user can reference it with # in the chat.
_avoid_: entity, element, item

**Object**
A text box, shape, image, chart, container, table or object group placed in a page, a slide or a sheet; every object is a thing.
_avoid_: element, figure, shape (for objects of other kinds)

**Holder**
The slide, layout, sheet, paragraph or object group that an object is at.
_avoid_: container, parent, owner

**Object layer**
The invisible layer of a page, a slide, a layout or a sheet that floating objects sit on, the same in all three apps.
_avoid_: canvas, overlay, drawing layer

**Object stack**
The objects of an object layer, or of an object group, in the order in which they lie over one another, front first. The text of a page and the cells of a sheet lie beneath it.
_avoid_: z-order, layers, depth

**Object group**
Two or more objects put together so that they move, scale, are held and are copied as one. It is itself an object, and so a thing, with a name of its own. Its objects are its members, which keep their own names and their own stack inside it; it can be a member of another group.
_avoid_: container (an object kind of its own), bundle, set

**Turning angle**
The angle, in whole degrees, by which an object is turned about its centre; a chart and a table have none, and neither has an object group that holds one.
_avoid_: rotation, angle (on its own), turn (for the angle)

**Chart**
A picture drawn from a document's data, specified by its data, kind and titles; an object on a sheet or a slide.
_avoid_: diagram, graph, plot

**Chart kind**
One way of drawing data, such as a bar chart, known by its purpose.
_avoid_: chart type, plot type, trace

**Catalogue of chart kinds**
All the chart kinds a person can choose from, arranged by purpose.
_avoid_: chart library, gallery

**Channel**
A role that a column or row of the source plays in a chart, such as x, y, size or colour; which channels there are depends on the chart kind.
_avoid_: encoding, dimension, mapping

**Subplot**
One of the pictures a chart is made of, with a source, a chart kind and channels of its own.
_avoid_: panel (part of the window), facet (a side of a look), small chart

**Table**
A named grid of cells whose first row names its columns: a named range in computes, an object in composes and creates.
_avoid_: grid, list

**Named range**
A named rectangle of cells in a computes document, from a single cell up, either kept by hand or filled by a formula's result.
_avoid_: name (in this sense), defined name, range name

**Style**
A named look, defined by its purpose, put into slots; every slot with the same style serves the same purpose.
_avoid_: format, formatting, look

**Facet**
One of four sides of a look, naming what can be set for it: text (how characters look), paragraph (how a stretch of text is laid out), box (the background, border and padding around content) and outline (a shape's paint). The values are always a style's own.
_avoid_: property group, aspect, CSS

**Style kind**
Which facets a style may hold, and so which slots it fits: a paragraph style (text, paragraph and box), a word style (part of text), a box style or an outline style. A style and the style it is based on are always of the same kind.
_avoid_: style type, category

**Palette**
The colours of a document, each named by what it means, shared by all its styles; with the styles it makes a theme.
_avoid_: colour scheme

**Palette colour**
One colour of a palette, named by what it means (accent, muted); every style that uses it follows when it changes.
_avoid_: colour role, swatch

**Theme**
A named set of styles together with the palette they refer to, which can exist without a document.
_avoid_: skin, look

**Stand-in font**
The font a document is shown in while the font it asks for is not here. The document keeps asking for its own font; the stand-in is temporary and is never written into the document or into an export. A stand-in with the same letter widths keeps the line breaks, but not the look.
_avoid_: substitute, replacement, fallback

**Missing font**
A font a document asks for that is not here and for which no stand-in with the same letter widths exists. It is shown in a stand-in anyway, so lines and pages may break differently from how the document was written.
_avoid_: unavailable font

**As written**
The state of a font the document asks for when the very font file it was written with is here.
_avoid_: installed, available

**Kept font**
A font file stored inside the document, so that it is shown the same on any device. A font that may only stay on one device is never kept.
_avoid_: embedded font (that is what an office file does when it is written), bundled font

**Font collection**
A group of font files added to a device together, by anyone using a desktop client or by a relay's administrator, with one licence record that says who may receive them.
_avoid_: font set, font package, font library

**Font source**
A place on the internet where Claudia knows an open font can be got, always in the same version, checked when it arrives. A person *gets* a font from a font source for the device she works on, with one click, when a document asks for it.
_avoid_: font provider, download site; and for the verb: download, fetch, install

**Template**
A named combination of layouts and a theme, made for a purpose; a new presentation starts as a copy of it and keeps no link to it.
_avoid_: master, POTX, design

**Layout**
A named arrangement of placeholders and other objects that a slide follows.
_avoid_: slide master, slide type

**Layout object**
An object on a layout that is not a placeholder, such as a logo or a footer line; every slide that follows the layout shows it, and a slide cannot change it without changing the layout.
_avoid_: master object, background element

**Placeholder**
An object on a layout, labelled by its purpose, that an object on a slide can take.
_avoid_: slot, frame

**Provisional layout**
A layout that a slide follows at once when a change to what the slide takes from its layout is made on that slide; it is named after the layout it came from, with a number, until a person names it. When no slide follows it any more and nobody named it, it goes away.
_avoid_: temporary layout, draft layout, copy of a layout

**Number format**
How the value of a cell reads (a percentage, an amount in euros, a date, a number of decimals), chosen for the cell itself, apart from its style, and never changing the value.
_avoid_: format (on its own), cell format, number style

**Language**
What a text is written in, stated by a person for the whole document, a paragraph, a cell, or a few words, apart from
its style; the most specific statement wins. "No language" means the words are never checked.
_avoid_: locale (that is the interface's language), dictionary language

**Container**
An object whose content is supplied and drawn by software outside claudia, such as LaTeX or Mermaid; its drawing is kept in the document, so that anyone can open it without that software.
_avoid_: rendered, rendered picture, embed, plug-in

**Slot**
A part of a document that always holds exactly one style: a paragraph, the words of a cell, the box of a text box. A thing may have several slots, each with its own purpose; some things have no slot, and many slots belong to no thing. A slot takes any style whose kind fits it.
_avoid_: element, styled item, container

**Purpose**
What something in a document is for: a style states it in words, and a column of a table takes one of the purposes of a computation (input, data, calculation, result).
_avoid_: role, function, intent

**Cell**
One box of a sheet or a table holding one value, with a style and a number format of its own; never a thing by itself, but a named range may be a single cell.
_avoid_: field, box

**Paragraph**
A stretch of text that takes one paragraph style; some of its words may take a word style besides.
_avoid_: block, line

**Word style**
A style for some words inside a paragraph, named by purpose (Emphasis, Strong, Code): it changes only how those characters look, never their size, and stands out from the paragraph around it. A character has at most one word style.
_avoid_: character style, inline style, mark, markup, direct formatting; bold or italic as names of what words are

**Styled words**
A stretch of a paragraph that takes one word style; a slot of its own.
_avoid_: run, span, marked words, formatted text

**Heading**
A paragraph whose style gives it a level in the outline of the document; the title is the top level.
_avoid_: title (except for the top level), caption, header

**Section**
A heading with everything after it up to the next heading of the same or a higher level, its lower headings included; it moves as a whole. The title starts no section.
_avoid_: chapter (except as the reader's word for a top-level section), part, block

**Run**
A stretch of a paragraph written by one author, whatever its style.
_avoid_: span; and never "run" for a stretch of one formatting, as Word uses it

**List**
A numbered or bulleted sequence of paragraphs that counts across the document; a list is a thing.
_avoid_: bullets, enumeration, numbering

**Item**
A paragraph that belongs to a list, at one of its levels.
_avoid_: bullet, point, entry

**Marker**
The bullet, dash, number or letter in front of an item, coming from its list, never typed.
_avoid_: bullet (for markers in general), numbering, label

**Marker scheme**
How a list's markers look, level by level.
_avoid_: numbering scheme, numbering, list style, bullet style

**Reference**
Words in a document's text or chat that point at a thing and always show it as it is now: in the text by its number, words, page or name, in the chat (written with #) by its name.
_avoid_: link, field, cross-reference, tag

**Mention**
The @ in a chat message that addresses it to one user.
_avoid_: ping, address

### Bibliographies

**Bibliography**
The bibliography entries a document holds, in the document itself, so that it reads the same wherever it is opened.
_avoid_: references, library, literature list

**Bibliography entry**
One work in a bibliography, kept as the BibTeX it was given; it has a name people find it by, which is worked out from its authors and year (with a letter after the year where two would be the same) until someone renames it, and a citation key.
_avoid_: reference, source, item, record

**Citation key**
The BibTeX name of a bibliography entry, unique in its bibliography and written out unchanged when the document is exported.
_avoid_: key (on its own), id, label

**Citation**
Words in a document's text that point at one or more bibliography entries and are shown as its citation style says.
_avoid_: reference, cite mark

**Citation style**
How a document writes its citations and its list of the works it cites.
_avoid_: format, template, citation format

### Writing tools

**Glasses**
A writing tool a person puts on for herself to see her text in one way (for spelling, readability, prose, or
alternative words) in the text's language; they leave glosses, change nothing in the document, and only she sees what
they show.
_avoid_: reader, checker, annotator, lens; "style" for the prose glasses (a Style is a named look)

**Gloss**
What glasses leave at a word or several words in a row, like a proofreader's mark or note in the margin: it says what is
worth a second look and why, sometimes with alternatives; she takes an alternative or dismisses the gloss.
_avoid_: finding, hint, annotation, suggestion; Remark (that is the ai's); run (for the words it covers)

**Alternative**
A word or words a gloss offers in place of the marked ones; taking one is the person's own edit.
_avoid_: suggestion, proposal, correction

**Document-specific dictionary**
Words a document accepts as correct for everyone working on it (names, terms of its subject), each with its
hyphenation if needed; owners and editors add to it.
_avoid_: own words, custom dictionary, user dictionary, exception list

### Menus

**Menu entry**
One line of a menu or a context menu that carries out an action.
_avoid_: menu item, command, option

**Context menu**
The menu a right press (or the menu key) opens on one thing, with the actions that concern that thing.
_avoid_: right-click menu, popup menu, pop-up

**Shortcut**
The keys that carry out an action without opening a menu.
_avoid_: key (alone: a key opens a document, see Key slot), hotkey, accelerator, key binding

**Greyed**
Said of a menu entry that is shown but cannot be used right now.
_avoid_: disabled, inactive, insensitive

### Window types

**Modal dialog**
Modal, movable, stays on top within the app window. Design: claudia

**Floating panel**
Non-modal, movable, stays above its document. Design: claudia.

**Docked panel**
Non-modal, attached to an edge of the window. Design: claudia

**Native dialog**
Window made by a desktop client through Neutralino or GTK.
Design: native OS
Example: File picking dialogs for import from disk.


### The ai at work

**Action**
Something a person can do in an app, by menu, shortcut or context menu: number a list, turn a shape, merge two cells.
_avoid_: feature, command, capability, function

**Action catalog**
The list of all actions of one app, kept so that nothing a person can do is forgotten when the ai is taught what it may do and see.
_avoid_: feature list, capability matrix

**AI mode**
How one person wants the ai to treat her requests in one document: act (it makes the change) or propose (it offers the change).
_avoid_: autopilot, review mode, permission, suggest

**AI server**
The program that runs a local model and answers questions to it over the network; a device starts its own, and later one may serve several.
_avoid_: AI host, model process

**AI provider**
What answers when someone asks the ai: the scripted stand-in, a model on the device's own computer, or Claude. The person chooses it in their device's settings.
_avoid_: engine, backend, connection, model

**Owner's consent**
A switch in a document that lets one named remote provider receive its content; it is off until the owner turns it on, and it records who did and when.
_avoid_: opt-in, permission

**Persona**
How the ai behaves in an app: its tone, how short it is, that it never invents, when it asks. Written once for each app, in the app's persona.md.
_avoid_: system prompt

**Proposal**
Changes to a document that are offered but not made, until a person accepts or rejects them; seen by everybody or only by the one who asked.
_avoid_: suggestion, tracked change

**Provider key**
The secret a device uses to reach a remote provider; once saved it is never shown again, only replaced or removed.
_avoid_: API key, token, access secret

**Remark**
A note the ai leaves at a place in a document that offers no change; a person dismisses it.
_avoid_: comment, annotation

**Remote provider**
An AI provider that sends a document's content out of the device; it answers only in a document whose owners have consented to it.
_avoid_: cloud AI

**Skill**
A recipe in an app's skills.md: how to do one kind of task there with the ai's requests, with a worked example. The ai is given only the skills for what it may do.
_avoid_: prompt, macro

**What-if**
A private copy of a document in which one person tries changes before carrying them out as one step.
_avoid_: sandbox, scratch copy, preview, branch
