// What the components of a document window ask of its session (E18.2): the state they draw, and what they can have done.
// An interface of its own, in groups by what they are about, so that a component knows no protocol: a session on
// protocol 4 (`protocol-4/device-composes-session.ts`) is as good to it as one on protocol 3, which goes later.
import type { DevicePeople } from './protocol-4/invitations'
import type { FileFormat, FileToSave } from './protocol-4.generated'
import type { PageSetupData } from '@claudia/layout'
import type { AccountApi } from './account-api'
import type { FontFileCheck } from './add-font'
import type { AiMode } from './ai-mode'
import type { Thing } from './chat-references'
import type { Toc } from './contents'
import type { DocumentFonts } from './document-fonts'
import type { FontsInDocument } from './fonts-in-document'
import type { GlassesLink, GlossView } from './glasses'
import type { ListHost } from './list-formatting'
import type { ObjectBody, Other, ParagraphAnchor, StyleTarget, VisualObject } from './objects'
import type { PaletteSession } from './palette-reset'
import type { ListItem, Paragraph, Pos } from './paragraphs'
import type { PreviewedSession } from './print/use-print'
import type { Picked, RedactionPlan } from './redaction'
import type { CiteMode, RefField, ReferenceTarget, Show, Shown } from './references'
import type { Filter, Item } from './replay'
import type { ScrapbookChange, ScrapbookView } from './scrapbook'
import type { PreviewAnswer, ReplaceAnswer, SearchAnswer, SearchLeave, SearchQuery } from './search'
import type { Section } from './sections'
import type { Handover } from './signing-handover'
import type { CssCheck, CssEdit, StyleView } from './style-css'
import type { StyleDeletionSession } from './style-deletion'
import type { TableInfo } from './tables'
import type { NameAndDescribeHost } from './use-name-and-describe'
import type { BaseState, ExportOptions, ExportedFile, HelpTopic, HelpTopicSummary, Notice, NoticeAction, PrivateNotesFile, SealedFile, ServerRefusal, TextState, UnprotectedFile } from './window-state'
import type { Wrap } from './wrap'

/** What a dialog about who may open the document asks for. */
export type AccountActions = Pick<AccountApi, keyof AccountApi>
type ListActions = ListHost['session']

/** What every part of a document window needs of its session: what to say to the person, and whether she may change
 *  anything. */
export interface WindowBasics {
  notice(text: string, kind?: Notice['kind'], actions?: readonly NoticeAction[]): void
  /** Whether this person may only look: a viewer, or anybody while looking at the past or at a preview. */
  readonly readOnly: boolean
  /** Tell someone who tried a change that she may only look at this document (CODE-98: said here only). */
  tellLookOnly(): void
  /** Send whatever is still waiting to be sent, before something that must see all of it (a checkpoint, an
   *  export). Nothing waits in an app that sends every change as it is made. */
  flush(): Promise<void>
  /** Round-trip time to the server right now, in milliseconds — `null` if there is no connection or the request
   *  failed. For the connection indicator's latency reading (E3.11); `ping` is a cheap no-op on the server. */
  ping(): Promise<number | null>
  /** Give this document my public key if signing is on in the desktop app (E2.14, D2207); never throws. The document
   *  keeps the first key it gets for me: the same again changes nothing, another is refused (`taken`, #916). */
  giveSigningKey(): Promise<Handover>
}

/** The history and the chat, looking at the document as it was, and going back to it. */
export interface HistorySession {
  undo(): Promise<boolean>
  redo(): Promise<boolean>
  saveCheckpoint(label: string | null): Promise<boolean>
  /** Says `text` in the chat, with how the person wants the ai to treat it if it is for the ai (D262). Always sent:
   *  a message without a mode means a client without the switch, which the server answers as *act* (UNSAID_MODE). */
  say(text: string): Promise<boolean>
  /** Owners: allow Claude to be sent this document's content when somebody asks `@ai` (`true`), or withdraw it. What the
   *  server answers is the state; every window of the document hears of the change as it happens (E7.11, D264). */
  setAiConsent(allowed: boolean): Promise<boolean>
  /** The person's choice of how the ai treats their requests in this document; kept for next time. */
  setAiMode(mode: AiMode): void
  /** The rows of the history as the replay's filter shows them. */
  replayItems(): Item[]
  /** Which row the playhead is on, `-1` when it is on none. */
  replayIndex(): number
  /** Start looking at the document as it was, at `revision` or at its latest change. */
  startReplay(revision?: string): Promise<void>
  /** Move the playhead `by` rows (or, with `unit: 'author'`, runs of rows by one person). */
  replayStep(by: 1 | -1, unit?: 'row' | 'author'): Promise<void>
  /** Move the playhead to row `index`; the views catch up with the last place it was told to go to. */
  replayGo(index: number): Promise<void>
  /** Visit only the changes, only the conversation, or both. */
  setReplayFilter(filter: Filter): void
  /** Should the views go to what each step touched? */
  setReplayFollow(follow: boolean): void
  /** Mark, besides what the step changed, every place that changed after it (D553), or stop doing so. */
  setReplayDifferences(on: boolean): Promise<void>
  /** Back to the present, where a deleted thing that a reference marked in the replay is not. */
  endReplay(): Promise<void>
  /** Propose going back to the document as it is at the step on show (D553). */
  proposeRestoreStep(): Promise<boolean>
  /** A read-only look at any line (active or hidden), without switching to it: for previewing before proposing. */
  peekBranch(branch: string): Promise<{ branch: string; revision: string | null; app: string; state_schema: string; state: unknown } | false>
  /**
   * Propose going back to a checkpoint. Carried out at once if you are the only owner or editor connected right
   * now; otherwise everybody in that group must agree (`state.restoreProposal`, `answerRestore`) — unless somebody
   * declines, which ends it right away.
   */
  proposeRestore(checkpoint: number): Promise<boolean>
  /** Propose making another line active again (the way back after a restore). Same consent as `proposeRestore`. */
  proposeSwitch(branch: string): Promise<boolean>
  /** Agree or decline the open proposal (`state.restoreProposal`). */
  answerRestore(agree: boolean): Promise<boolean>
  /** Take back the open proposal: only the person who made it, or an owner. */
  withdrawRestore(): Promise<boolean>
  /** Owners only: permanently forget every hidden line (everything a restore ever left behind). */
  discardSideHistory(): Promise<boolean>
  /** Owners only: choose how silence at a proposal's deadline is read (`state.restorePolicy`). */
  setRestorePolicy(policy: 'consensus' | 'veto'): Promise<boolean>
}

/** Taking content out of the history (E3.14). */
export interface RedactionSession {
  /** Work out what redacting `picked` would do (D721): nothing changes. A sentence instead of a plan when it cannot be,
   * for the dialog to show in place (a notice would sit behind it). */
  planRedaction(picked: Picked): Promise<RedactionPlan | string>
  /** Show the document as `plan` would leave it, with the places it changes marked, until `endPreview`. A plan that is
   * not allowed, or changes nothing people see, shows the present. */
  previewRedaction(plan: RedactionPlan): Promise<void>
  /** Back to the present after a preview. */
  endPreview(): Promise<void>
  /** For blanking part of an imported workbook (D723): the part a range the person wrote names, on the sheet on show;
   * `null` where the app has no cells, or the text is not a range. */
  redactionRangePart(_range: string): string | null
  /** Carry out the redaction `plan` showed for `picked` (D229): the dependents it named are the confirmation that they
   * were shown. Afterwards `note`, if any, goes to the chat (D728). The views follow the `redacted` event. */
  redact(picked: Picked, plan: RedactionPlan, note?: string): Promise<boolean>
}

/** The things of the document that have names, references to them, and the way back after a jump (E5.20, D1312). */
export interface ThingsSession {
  /** The current name of a thing: what it was renamed to, else what it has, `undefined` for one this view does not know. */
  nameOf(id: string): string | undefined
  /** Is this thing known to be gone from the document as shown (a reference to it then says so)? */
  isGone(id: string): boolean
  /** The things a `#` in the chat may offer: those with a name, in sight. */
  thingsToReference(): Promise<Thing[]>
  /** How many things in sight have no name yet (a document from before names): `#` offers to name them. */
  unnamedInView(): Promise<number>
  /** Name everything that has no name (a document from before names) in one step of the history; how many were named. */
  nameUnnamed(): Promise<number>
  /** The thing to write a reference to: named already, or named now if it had no name (the first reference to it names it). */
  thingToReference(id: string): Promise<Thing | null>
  /** What a click on a reference does: take the view to the thing and mark it. For a thing that is gone, a replay at the last
   * moment it was there. */
  goToThing(id: string, retry?: boolean): Promise<void>
  /** The view says where it is showing the top of the document, in its own words, when asked (D1312). */
  setAnchorProvider(provider: (() => string | null) | null): void
  /** "Back where I was" (D1312): show the holder the person was in, and ask the view for the place it was at. */
  goBack(): void
  /** The person went on from where the jump took them (typed, clicked into the text): the way back is let go. */
  clearBack(): void
}

/** The fonts of the document (E3.13). */
export interface FontsSession {
  /** The font files the editors draw this document with (E3.13 h, D1045); `null` outside a browser. */
  readonly fonts: DocumentFonts<unknown> | null
  /** The fonts this document asks for and what each is shown with here (Format ▸ Style ▸ Fonts…, the notice on
   * opening; E3.13 slice i). An answer that says nothing when the server does not know the request (an older one) or
   * fails: the dialog then lists nothing, and no notice is shown. */
  fontsInDocument(): Promise<FontsInDocument>
  /** Get and Get all in Fonts… (D1800, D1802): the server gets `families` from their font sources and pins them in one
   *  step. Not queued behind the person's typing as a change is: it answers late (D1823), when every download is done
   *  or has failed, and her other changes go on meanwhile. How each goes comes as `fonts_getting` (`fontsGetting`).
   *  `false` after telling her why it was refused. */
  getFonts(families: string[]): Promise<boolean>
  /** Replace…: every style that sets `family` asks for `by` instead, as one step (D1052). */
  replaceFont(family: string, by: string): Promise<boolean>
  /** Use this version: pin a family shown in another version to the files here, as a step (D1054). */
  useThisVersion(family: string): Promise<boolean>
  /** Also keep the fonts this server has, on or off: a step in the history (D1053). */
  keepServerFonts(on: boolean): Promise<boolean>
  /** Add font…, first step (D1056): what one font file (`data`, base64) is and whether the document may keep it for
   *  `family`. Changes nothing. `null` after telling the person why it could not be checked. */
  checkFontFile(family: string, name: string, data: string): Promise<FontFileCheck | null>
  /** Add font… ▸ Only to this document: keep the checked files (`files`, their hashes) as a step (D1056). */
  addFont(family: string, files: string[]): Promise<boolean>
  /** Add font… ▸ Add to <server> (`files`, the checked files' hashes), or Add to server… on a kept font (no `files`),
   *  with the administrator's sign-in `admin` (D1057, D1058). `null` when it worked; otherwise what the server said, in
   *  words, for the dialog to show (`unauthorized`: the sign-in was not taken, and nothing changed). */
  addFontToServer(params: { family: string; admin: string; licence: string; files?: string[] }): Promise<ServerRefusal | null>
}

/** A file made for another program, which the device holds until it is given up; or why there is none. */
export type MadeFile = { made: FileToSave } | { refused: 'failed' | 'not_built' }

/** Files for other programs, made by the claudia device of the document as this window shows it (D3256). */
export interface OfficeFiles {
  /** Has one made, with what is still being typed; it takes the place of the one before. */
  make(format: FileFormat): Promise<MadeFile>
  /** The file itself, as often as it is asked for; `forgotten` once the device doesn't hold it any more. */
  fetch(made: FileToSave): Promise<Blob | 'forgotten' | 'failed'>
  /** Stops making it, or has the device forget it. */
  giveUp(): void
}

/** What leaves the document as a file or on paper. */
export interface FilesSession {
  /** The document as Claudia's own sealed file, for File ▸ Download (D110): the whole file for an owner, the file
   * with only your own key slot for an editor, and for a viewer only what the content key opens. `data` is base64.
   * Confirmed with your own current password, which is also what finds your slot. `false` after saying why not. */
  downloadClaudia(password: string): Promise<SealedFile | false>
  /** Files for other programs; missing on protocol 3. */
  readonly officeFiles?: OfficeFiles
  /** The same on protocol 3, for sheets and slides until they are on protocol 4 (#1138): `data` is base64, and `losses` are
   *  codes, which the dialog says in words (`lib/export-losses.ts`). */
  exportOffice?(format: string, options?: ExportOptions): Promise<ExportedFile | false>
  /** File ▸ Export… ▸ Claudia, unencrypted (D1270): one zip anybody can read, with the content and, if an owner asks
   * (`includeHistory`), the history with its hidden branches and the chat. No keys, no passwords, no people. The server
   * records the export for you (D1271). `false` after saying why not (an editor or a viewer asking for the history). */
  exportClaudia(includeHistory?: boolean): Promise<UnprotectedFile | false>
  /** Your private notes as one HTML page to keep (D2123), `data` base64; `false` after saying why not. Owners and
   * editors only. It is not an export of the document, and the server does not record it. */
  exportPrivateNotes(): Promise<PrivateNotesFile | false>
  /** Tell the server that this window has just printed or saved a PDF of the document (D1271), so that it is
   * recorded for you: `kind` is `print` or `pdf`. Called when the file is saved or the page sent to the printer, not
   * when the preview opens. It is a report of what Claudia's own screens did, not a guarantee. `false` after saying
   * why not (a server that does not record, or more reports than it takes in a minute). */
  reportOutput(kind: 'print' | 'pdf', pages: number): Promise<boolean>
}

/** Her scrapbook in this document (E16.7). */
export interface ScrapbookSession {
  /** Your scrapbook as it is (E16.7, D2122): its notes and folders, a picture by its id only; `false` after saying why
   * not. Owners and editors only, each her own; nothing of it reaches anybody else or the history. */
  scrapbook(): Promise<ScrapbookView | false>
  /** One change to your scrapbook; it answers the scrapbook as it now is, or `false` after saying why not. */
  changeScrapbook(change: ScrapbookChange, params: Record<string, unknown>): Promise<ScrapbookView | false>
  /** The picture of one of your notes, base64; `false` after saying why not. */
  scrapbookImage(image: string): Promise<string | false>
}

/** The help topics (E13.5). */
export interface HelpSession {
  /** Help topics whose title, tags or what-they-explain mention `query`; every topic, by title, if `query` is
   * blank. The same for every app — a topic names the apps it is for itself. */
  helpSearch(query?: string): Promise<HelpTopicSummary[] | false>
  /** One help topic in full, by the id a `helpSearch` result gave. */
  helpTopic(id: string): Promise<HelpTopic | false>
}

/** Who may open the document. */
export interface PeopleSession {
  /** Sharing, roles, the roster, one's own password, leaving and handing over (`lib/account-api.ts`). */
  readonly account: AccountActions
  /**
   * Owners: make a new recovery key (the old one stops working). It is shown once and the server keeps nothing of it,
   * so whoever calls this must show it to the person at once. `null` if there is none; unless `quiet`, the person is
   * told why (a server may simply keep no recovery keys).
   */
  newRecoveryKey(options?: { quiet?: boolean }): Promise<string | null>
}

/** Typing in the text and selecting in it. Places are a paragraph and UTF-16 units in it. */
export interface TextEditingSession {
  /** The caret or selection as the person sees it moved (clicks, arrow keys). */
  setSelection(anchor: Pos, focus?: Pos): void
  /** The page's caret or selection reaches into the words typed but not sent yet (Home or Shift+Home right after
   *  typing): they go out now, and then `anchor` and `focus` are selected, places in the paragraph as it will be with
   *  them (UTF-16 units, as the page counts), instead of the caret going behind them (D1350, UX-100). While they are not
   *  sent the paragraph does not have them, so before and after them are one place in it, and only the page knows. */
  selectOnceSent(anchor: Pos, focus: Pos): void
  /** The selection, first position first; `null` if there is no text yet. */
  range(): [Pos, Pos] | null
  isCollapsed(): boolean
  selectedText(): string
  /** Type: the characters appear at once, and are sent when the word ends. */
  type(text: string): void
  /**
   * Enter: ends the paragraph at the caret (a selection is replaced). In an item the server gives the new paragraph the
   * same item; an *empty* item is the way out instead: one level out, and at the first level out of the list (E9.21).
   * At the end of a paragraph that something floats from, that stays where it is (D1781).
   */
  newline(): Promise<boolean> | undefined
  /** Put text in place of the selection (paste; Enter). */
  replaceSelection(text: string): Promise<boolean> | undefined
  paste(text: string): void
  /** Pasted text that is one fenced block (```latex … ```) of a type the server makes becomes a container at `place`
   * (D560); its id, or `null` if it is not such a block (the caller pastes it as text then). */
  pasteFence(text: string, place: { paragraph: string; offset: number }): Promise<string | null>
  /** The selected text, which is then taken out. */
  cut(): string
  /** Backspace (`word`: Ctrl+Backspace). Before the first character it joins the paragraph to the one before. */
  deleteBackward(word?: boolean): void
  /** Delete (`word`: Ctrl+Delete). At the end of a paragraph it joins the next one to it. */
  deleteForward(word?: boolean): void
  /** Tab and Shift+Tab: in a list item they move it in or out. `false` where the key is not ours (a plain paragraph). */
  tab(back: boolean): boolean
  /** An empty paragraph after `paragraph` and after what hangs from its end, such as a table at the end of the text
   *  (D1331); the caret goes to it. Its id, or `null` when the server refused (the person is told why). */
  addParagraphAfter(paragraph: string): Promise<string | null>
  setSightProvider(provider: (() => readonly string[]) | null): void
}

/** The styles, the palette and the page. */
export interface TextStylesSession extends PaletteSession, StyleDeletionSession {
  readonly state: TextState
  /** The style of the paragraph the caret is in. */
  currentStyle(): string
  /** Give the paragraphs of the selection this style. */
  setStyle(style: string): Promise<boolean> | undefined
  styleView(id: string): StyleView | undefined
  /** The styles as a style menu wants them, in the order the server lists them. */
  styleViews(): StyleView[]
  /** How many paragraphs have each style. */
  uses(): Record<string, number>
  /** Change a style for everything that has it — and for the styles based on it, where they say nothing (D73). */
  changeStyle(style: string, edit: CssEdit): Promise<boolean>
  renameStyle(style: string, name: string): Promise<boolean>
  /**
   * Change only the selected paragraphs: each style among them is deviated from, which makes a new style that is named
   * later (D75). Paragraphs that had the same style get the same new style.
   */
  deviateStyle(edit: CssEdit): Promise<boolean>
  /** What the server makes of this CSS text, line by line. A read: viewers may ask it too. */
  checkCss(text: string): Promise<CssCheck | null>
  /** Give a colour role another colour: every style that meant it follows, and so does every object (D200). */
  setRole(role: string, colour: string): Promise<boolean>
  /** Number a heading style in a list (`"none"`: not numbered; `null`: as its parent). */
  setStyleNumbering(style: string, numbering: string | null): Promise<boolean>
  /** Make a style give its paragraphs a heading level (E9.22): a level, `'body'` for none, `null` as its parent. */
  setHeadingLevel(style: string, level: number | 'body' | null): Promise<boolean>
  /** Lay the text out on another page (D904): one step in the history, for everybody. */
  setPage(setup: PageSetupData): Promise<boolean> | undefined
  /** Put a style into one slot of these targets (`apply_style`). */
  applyObjectStyle(targets: StyleTarget[], style: string, slot: string): Promise<boolean>
  /** Change these targets only, in one slot: a new style from `parent`, named later (`deviate`, D75, D309). */
  deviateObjectStyle(parent: string, targets: StyleTarget[], slot: string, edit: CssEdit): Promise<boolean>
  /** Every object of the document, for the use counts beside the style names. The client's `VisualObject` is flat
   *  (`ObjectBody & { anchor }`), so an object is already a body. */
  bodies(): ObjectBody[]
}

/** Lists and their numbering. */
export interface TextListsSession extends ListActions {
  /** The list item the caret is in, or `null`. */
  currentItem(): ListItem | null
  /** The scheme (`bullets`, `numbers`) of the list the caret's item belongs to, or `null`. */
  currentScheme(): string | null
}

/** Sections and the table of contents. */
export interface SectionsSession {
  /** The sections of the text, worked out from the paragraphs held here, so they follow typing without asking. */
  sections(): Section[]
  /** The colleagues writing in each section, by its heading (D1983): those whose zone is held, not those who only look. */
  sectionWriters(): Map<string, string[]>
  /** Put the section of `heading` right before the heading `before`, or at the end of the text with `null`: one step,
   * for everybody (D1980). Somebody writing at that place refuses it (D1981), and the person is told who. */
  moveSection(heading: string, before: string | null): Promise<boolean>
  /** Promote (`-1`) or demote (`1`) the heading `heading` one level, by the built-in heading style of the new level
   * (D1984): one step, the headings under it keep theirs. `false` when there is no level that way. */
  changeHeadingLevel(heading: string, by: 1 | -1): Promise<boolean>
  /** The style `changeHeadingLevel` would give the heading, `null` when there is no level that way. */
  levelStyleOf(heading: string, by: 1 | -1): string | null
  /** The table of contents the caret is on, or `null`. */
  currentContents(): Paragraph | null
  /** Put a "Contents" paragraph and a table of contents at the caret, as one step; the caret goes onto the table. */
  insertContents(): Promise<boolean>
  /** Give a table of contents (in creates: an agenda) other options; the entries come back as a `generated` event. */
  setContents(paragraph: string, options: Toc): Promise<boolean>
  /** Take a table of contents away (its "Contents" paragraph stays, as the author's words). */
  removeContents(paragraph: string): Promise<boolean>
}

/** References, citations and the bibliography. */
export interface ReferencesSession {
  /** What a reference can point at, for the picker: headings, numbered items, named things (`query` filters). */
  referenceTargets(query?: string): Promise<ReferenceTarget[]>
  /** Put a reference to `target` at the caret (in place of the selection), showing `show`; the caret goes after it. */
  insertReference(target: string, show: Show): Promise<boolean>
  /** Cite the bibliography entries `entries` (their ids) at the caret, in place of what is selected (E9.16, D2186):
   *  one step, as typing is; the caret goes after the citation. */
  insertCitation(entries: string[], mode?: CiteMode): Promise<boolean>
  /** Make the `index`-th reference of a paragraph show `show` (Show As). */
  setFieldShow(paragraph: string, index: number, show: Show): Promise<boolean>
  /** The reference at a place of the text (the character after `at`), as `{paragraph, index, field, shown}`, or `null`. */
  referenceAt(at: Pos): { paragraph: string; index: number; field: RefField; shown: Shown | undefined } | null
  /** Add one BibTeX entry to the bibliography, as one step (E9.15). `null` when it was added; else why not: the
   *  server's sentence for what is not one entry or a citation key the bibliography has (said where it was typed, so
   *  it can be put right), or `''` when the failure was told the usual way. */
  addBibliographyEntry(bibtex: string): Promise<string | null>
  /** Give the bibliography entry `entry` the name `name`, or back its worked-out name for `''` (D2185). A name another
   *  entry has is told as any refusal is. */
  renameBibliographyEntry(entry: string, name: string): Promise<boolean>
}

/** The languages of the document, its paragraphs and words (E17.7), and her glasses (E17.6). */
export interface LanguagesSession extends GlassesLink {
  readonly state: TextState
  /** Say which language the document is written in (D915), or `null` for not known: one step, for everybody. */
  setLanguage(language: string | null): Promise<boolean>
  /** The language stated for the paragraph with the cursor: a tag, `zxx` (no language), or `null` (the document's). */
  paragraphLanguage(): string | null
  /** The language stated for the words selected, when they all state the same; `null` when none states one, and
   *  `undefined` when they differ. A cursor reads the word it is in. */
  wordsLanguage(): string | null | undefined
  /** State the language of the selected paragraphs (`zxx`: no language; `null`: the document's again): one step. */
  setParagraphLanguage(language: string | null): Promise<boolean>
  /** State the language of the words selected, across paragraphs too (`zxx`: no language; `null`: the paragraph's
   *  again): one step. `word`: a cursor states the word it is in; without it, a cursor states nothing. */
  setWordsLanguage(language: string | null, word?: boolean): Promise<boolean>
  /** Take a gloss whose remedy is a step (E17.7): the paragraph gloss's "Set its language to …". Only the steps a gloss
   *  is known to offer are sent, whatever a gloss says. */
  takeGlossAction(gloss: Pick<GlossView, 'action'>): Promise<boolean>
}

/** The objects that float over the text (D560). */
export interface ObjectsSession extends NameAndDescribeHost {
  /** The objects that hang from the paragraph `paragraph`, front first in the text's one stack (D1740, D1754). */
  objectsIn(paragraph: string): VisualObject<ParagraphAnchor>[]
  /** Where an object hangs, in the units of the screen (the server counts characters, the page UTF-16 units), or `null`
   * while its paragraph is not known here. */
  placeOf(o: VisualObject<ParagraphAnchor>): { paragraph: string; offset: number } | null
  /** Select an object (`null`: none), which locks it as in the other apps (D1223); a colleague who has it locked keeps
   * it, and the person is told. The lock replaces the words held round the caret, which are held again once no object
   * is selected.
   * `paragraph` is the one a new object hangs from, before the server has told of it. */
  selectObject(id: string | null, paragraph?: string): Promise<void>
  /** The objects of this text that colleagues have selected, and whether they have them locked. */
  selectedByOthers(): Other[]
  /** Where an object lies in its stack: its `place` (0 is the front, D1740) among `of` objects; `null` for one this view
   *  holds in no stack. */
  stackPlace(id: string): { place: number; of: number } | null
  /** Hang a container of `type` from `place` (a paragraph and a place in it, in screen units); its id, or `null` after
   * telling the person why not. It is selected, ready to be written in. The words go above and below it, as they do
   * for a new picture (D1334). */
  addContainer(type: string, place: { paragraph: string; offset: number }, size: { w: number; h: number }): Promise<string | null>
  /**
   * Import a picture from disk and hang it from `place` (a paragraph and a place in it, in screen units); its id, or
   * `null` after telling the person why not. It is selected. `data` is the file's bytes, base64 (`lib/images.ts`'s
   * `fileToBase64`); `sourcePath` is the file's full path if the caller could get one — a plain web browser cannot,
   * for its own security — and `null` if not. The same request as creates' (`add_image`), with a place in the text.
   */
  addImage(picture: { data: string; alt: string; sourceName: string; sourcePath: string | null; decorative?: boolean; fit?: boolean }, place: { paragraph: string; offset: number }, size: { w: number; h: number }, wrap?: Wrap): Promise<string | null>
  /** Edit ▸ Text Box: an empty text box, written in as a container is not (its words are a paragraph). */
  addTextBox(place: { paragraph: string; offset: number }, size: { w: number; h: number }, wrap?: Wrap): Promise<string | null>
  /** Edit ▸ a shape of the library. */
  addShape(shape: string, place: { paragraph: string; offset: number }, size: { w: number; h: number }, wrap?: Wrap): Promise<string | null>
  /** Changes the text of a container; a text that is the same as it is is not sent. `false` after saying why not. */
  setContainerSource(id: string, source: string, params?: Record<string, unknown> | null): Promise<boolean>
  /** Write the words of an object (a text box or a shape on a slide or in a text) as a person typed them (step G): the
   * server changes only what differs, so the words that stay keep who wrote them. One step in the history (D1232). */
  writeWords(id: string, text: string): Promise<boolean>
  /** How the text flows round an object (D1061); `gap` is how far it keeps from it (left out: the object's own). */
  setWrap(id: string, wrap: Wrap, gap?: number): Promise<boolean>
  /** What the key of Format ▸ Wrap Text does (D1064): the object `id` goes on to the next mode; the mode it has now, or
   * `null` when there is no such object or the server would not. */
  cycleWrap(id: string): Promise<Wrap | null>
  /** Hang an object from another place of the text. `away` is how far it floats from that character (D1023): left out,
   * the object keeps the offset it has. */
  moveObject(id: string, place: { paragraph: string; offset: number }, away?: { dx: number; dy: number }): Promise<boolean>
  resizeObject(id: string, w: number, h: number): Promise<boolean>
  /** Turn an object to `rotation` whole degrees clockwise about its centre (D1021): one step in the history. The server
   *  keeps it where it must be (on its slide or page, D1022) and refuses a turn that cannot fit, or a chart's. */
  rotateObject(id: string, rotation: number): Promise<boolean>
  removeObject(id: string): Promise<boolean>
}

/** The tables in the text (E9.32). */
export interface TablesSession {
  /** The box the caret is in; `null` when it is not in a table. */
  focusBox(box: TextState['box']): void
  /** The table the caret is in, or `null`. */
  boxTable(): TableInfo | null
  /** Put a table after the paragraph `place` is in: `rows` by `cols` boxes, the first `headerRows` the header. Its
   *  object's and its own id, or `null` when the server refused (the person is told why). */
  addTable(place: { paragraph: string; offset: number }, size: { rows: number; cols: number; headerRows: number }): Promise<{ object: string; table: string } | null>
  /** Type `text` into a box, in place of the words it has. One line: a line break becomes a space (D1212). */
  setBox(table: string, row: string, col: string, text: string): Promise<boolean>
  /** `place` is `{ after: id }` or `{ before: id }`. */
  insertRows(table: string, place: { after: string } | { before: string }, count?: number): Promise<boolean>
  deleteRows(table: string, ids: string[]): Promise<boolean>
  insertColumns(table: string, place: { after: string } | { before: string }, count?: number): Promise<boolean>
  deleteColumns(table: string, ids: string[]): Promise<boolean>
  sortRows(table: string, column: string, descending?: boolean): Promise<boolean>
  /** `options` has any of `header_rows`, `banded`, `look`, `placement`, `width` (the server's `set_table_options`). */
  setTableOptions(table: string, options: Record<string, unknown>): Promise<boolean>
  /** `changes` has any of `kind`, `total`, `width` (the server's `set_column`). */
  setColumn(table: string, column: string, changes: Record<string, unknown>): Promise<boolean>
  mergeCells(table: string, row: string, col: string, rows: number, cols: number): Promise<boolean>
  splitCell(table: string, row: string, col: string): Promise<boolean>
  /** Take a table away with the object that shows it; undo brings it back. */
  removeTable(table: string): Promise<boolean>
  /** The tables with their total rows (E9.32), for printing: read when the preview opens. The objects, their outlines,
   * pictures and containers are the ones this window holds (D1701). An older server, which has no tables, refuses. */
  printTables(): Promise<TableInfo[]>
}

/** Search & replace (E9.28). */
export interface SearchSession {
  /** What a search finds on `scope` (the app's own: computes `{}`, `{sheet}`, `{sheet, range}`; composes `{}`, `{section}`,
   *  `{range}`; creates `{}`, `{slide}`), in the kinds of text asked for.
   *  `null` when it could not be asked: a search runs while she types, so a failure makes no noise. */
  searchFind(query: SearchQuery, kinds: string[], scope: object): Promise<SearchAnswer | null>
  /** What a replacement would change and what it would skip (and why); nothing is changed. */
  searchPreview(query: SearchQuery, kinds: string[], scope: object, leave: SearchLeave[]): Promise<PreviewAnswer | null>
  /** Replaces, in one step of the history; `false` after telling the person why it did not work. */
  searchReplace(query: SearchQuery, kinds: string[], scope: object, leave: SearchLeave[]): Promise<ReplaceAnswer | false>
}

/** What the ai proposes in the text. */
export interface ProposalsSession {
  accept(id: string): Promise<boolean> | undefined
  reject(id: string): Promise<boolean> | undefined
}

/** What a person can still do when their document's file was deleted or replaced while it was open (D3230). */
export interface LostFileActions {
  /** All of the text the window shows, a line for each paragraph: it may be the last copy there is. */
  text(): string
  /** Go on with the file that is there now; does nothing unless the file was replaced. */
  openNew(): void
}

/** The session of a document window, whatever the app: what its frame, its panel and its dialogs use. */
export interface DocumentWindowSession
  extends WindowBasics, HistorySession, RedactionSession, ThingsSession, FontsSession, FilesSession, ScrapbookSession, HelpSession, PeopleSession {
  readonly state: BaseState
  /** Which menu actions this session can do; the others say that they are not in this build yet (`notBuilt`). Absent:
   *  all of them. */
  readonly builtActions?: ReadonlySet<string>
  /** Say that what the person asked for is not in this build yet. */
  notBuilt?(): void
  /** Absent where a document's file is not the person's own to delete, as on a server. */
  readonly lostFile?: LostFileActions
  /** Inviting with a one-time code, on a claudia device (Taiga #1214); elsewhere people are let in with a password. */
  readonly invitations?: DevicePeople
}

/** The session of a composes window: a document window's, and what its text, its panels and its dialogs use. */
export interface ComposesWindowSession
  extends DocumentWindowSession,
    TextEditingSession,
    TextStylesSession,
    TextListsSession,
    SectionsSession,
    ReferencesSession,
    LanguagesSession,
    ObjectsSession,
    TablesSession,
    SearchSession,
    ProposalsSession,
    PreviewedSession {
  readonly state: TextState
}
