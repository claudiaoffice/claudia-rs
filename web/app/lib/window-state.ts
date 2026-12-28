// What a document window shows, as its components read it: the state every app's window has, and a text's (composes').
// The sessions keep it, each from its own protocol; nothing here knows of one.
import type { FileLost } from './lost-file'
import type { WhyOut } from './protocol-4.generated'
import type { AuditRow } from './audit'
import type { ConsentView, Via } from './ai-provider'
import type { AiMode } from './ai-mode'
import type { ContainerDef, RenderOutcome, RenderType } from './containers'
import type { BranchInfo, Region, RestoreProposal, Result } from './protocol'
import type { FontGetting } from './fonts-in-document'
import type { Filter } from './replay'
import type { ImageAsset } from './images'
import type { PaletteEvent, VisualObject, ParagraphAnchor, StyleModel } from './objects'
import type { GlossFrame } from './glasses'
import type { Paragraph, Pos } from './paragraphs'
import type { PageSetupData } from '@claudia/layout'
import type { ListInfo, SchemeInfo } from './numbering'
import type { StyleView } from './style-css'
import type { TableInfo } from './tables'
import type { BibliographyEntry } from './bibliography'

/** One thing an export could not put into the file, as a code for the interface to put into words (E12.6). */
export interface ExportLoss {
  kind: string
  detail: string
  count: number
}

/** What an export is asked for with beside its format: tracked changes and descriptions as comments (composes), and the
 * pictures of charts a format has no chart for, `{object id: base64 PNG}` (computes, D1942). */
export interface ExportOptions {
  trackedChanges?: boolean
  descriptionComments?: boolean
  chartPictures?: Record<string, string>
}

/** What `export_office` answers: the file as base64, and for formats that can tell, what it could not hold. */
export interface ExportedFile {
  format: string
  content_type: string
  data: string
  losses?: ExportLoss[]
}

/** A person's private notes as one page to keep (D2123). */
export interface PrivateNotesFile {
  filename: string
  content_type: string
  data: string
}

export interface UnprotectedFile {
  format: 'claudia-unencrypted'
  filename: string
  content_type: string
  data: string
  parts: string[]
}

export interface Person {
  id: number
  user: string
  color: string
}

export interface Step {
  revision: string
  author: string | null
  origin: 'do' | 'undo' | 'redo'
  time: string
  label: string
  summary: string
  of?: string | null
  /** The command's kind (`core.Redaction` for the record of a redaction); absent from an older server. */
  kind?: string
  /** Its content was taken away (D720). */
  redacted?: boolean
  /** The import of an owner's export: the history and chat of the original, oldest first, as text (D2005). */
  original?: OriginalLine[]
}

/** One line of the history of the original (D2005): a step as its history said it, or a message for everybody
 *  (`said`). `who` is a name as text, not a person of this document. */
export interface OriginalLine {
  when: string
  who: string | null
  what: string
  said: boolean
}

export interface ChatMessage {
  number: number
  author: string
  to: string
  text: string
  time: string
  at: string | null
  /** Its words were taken away (D724). */
  redacted?: boolean
  /** Who answered, for a message of the ai (E7.11). */
  via?: Via
}

/** A saved checkpoint, as `checkpoints` declares it (D2161): the revision it `marks`, and the `entry` of its label in
 *  the log with its `time`, which one heard of in a `checkpoint` event does not have. */
type DeclaredCheckpoint = Result<'checkpoints'>[number]

export type CheckpointInfo = Omit<DeclaredCheckpoint, 'entry' | 'time'> & Partial<Pick<DeclaredCheckpoint, 'entry' | 'time'>>

export interface Notice {
  id: number
  kind: 'info' | 'warning' | 'error'
  text: string
  /** What the notice offers to do, as buttons ("Undo", D1750); the keyboard has its own ways to each. */
  actions?: readonly NoticeAction[]
}

export interface NoticeAction {
  label: string
  run: () => void
}

/** A `help_search` result: everything but the body (E13.1, E13.3). */
export interface HelpTopicSummary {
  id: string
  title: string
  apps: string[]
  tags: string[]
}

/** A `help_topic` result: the whole topic, its `body` Markdown shown as plain text for now (D30 is not wired up
 * for help yet — this iteration's own scope decision, not a property of the topic format). */
export interface HelpTopic extends HelpTopicSummary {
  language: string
  explains: string[]
  body: string
}

/** Looking at the document as it was (D551): where the playhead stands, and what the views are showing. */
export interface ReplayState {
  /** Which rows the history shows, and the wheel visits. */
  filter: Filter
  /** The row the playhead is on: `c:<revision>` for a change, `m:<number>` for a chat message. */
  row: string
  /** The step the views show: the document after this revision. */
  revision: string
  /** Do the views go to what the step touched? */
  follow: boolean
  /** How many changes others made since the replay began, which the views do not show. */
  newer: number
  /** Is a step still being loaded? */
  loading: boolean
  /** What the step touched, for the views to point at. */
  focus: Region[]
  /** Does the view also mark what changed after this step ("Show differences from now", D553)? */
  differences: boolean
  /** Where the document changed after this step, while `differences` is on; empty otherwise. */
  changed: Region[]
  /** Were there more places than `changed` lists? */
  changedMore: boolean
}

/** What a reference has just taken the view to (E5.20, D551): the thing, and the slide, sheet or paragraph it is on. The view
 * marks the thing for a moment (`POINT_MS`); the way back (`WayBack`) lives longer. */
export interface Pointed {
  id: string
  holder: string | null
  /** Marked until the replay it is shown in ends, not for a moment: a deleted thing, in the last moment it was there. */
  lasting?: boolean
}

export const POINT_MS = 3000

/** Where the person was before a jump (D1312): the slide, sheet or paragraph in view, and the place the view said it
 * was showing at the top (a paragraph id, a cell, a slide id: the view's own words; `null` if it said none). It lasts
 * until it is used, the person types or clicks into the text, or the next jump takes its place. */
export interface WayBack {
  holder: string | null
  anchor: string | null
}

/** A request to the view to scroll to a place it reported earlier; `nonce` changes with every request, so that asking
 * for the same place twice is seen twice. */
export interface ScrollBack {
  anchor: string
  nonce: number
}

/** What all three apps keep of the object layer, the styles, the palette and the language, the same way (D1432). An app's
 *  state narrows the types (its own anchor, its own style type). */
export interface ObjectLayerState {
  /** The objects, by id. */
  objects: Record<string, VisualObject>
  /** By holder (a sheet, a paragraph, a slide): the ids of its objects, the one in front last. */
  order: Record<string, string[]>
  /** The decoded pictures the document holds, by id. */
  images: Record<string, ImageAsset>
  /** The outlines the shapes among the objects are drawn with, by id. */
  shapes: Record<string, { id: string }>
  /** The document's styles, by id, in the order the server lists them; they carry the resolved colours (D200). */
  styles: Record<string, { id: string }>
  /** The document's colour roles and how they read against each other (D200). */
  palette: PaletteEvent | null
  /** The language the document is written in (D915), a BCP 47 tag; `null` when not set, `undefined` for a server that
   *  does not know languages. */
  language: string | null | undefined
}

/** Why the server did not take a font: `unauthorized` (no administrator's sign-in it accepts), `command_error`, or
 *  `failed` (told to the person already). */
export interface ServerRefusal {
  code: string
  message: string
}

export interface BaseState extends ObjectLayerState {
  /** What the document is called, where its id is not its name (D3097); empty when it has none. */
  name?: string
  /** The sentence of the bar across the window, in place of the window's own; empty for no bar. */
  bar?: string
  /** What the connection indicator says, in place of its own words. */
  linkWords?: string
  /** Which app the document belongs to (`computes`, `composes`): the server says so when it welcomes us. */
  app: string
  /** The server's own address (`host` or `host:port`, as `location.host`/`socketUrl` use it) — whichever one this
   *  session actually opened a socket to, not necessarily the page's own (E3.11, "knowing which server you're on";
   *  the Open dialog can connect to a bookmarked server other than the one the page was loaded from). Blank only
   *  before the first connection has told us. */
  host: string
  /** How the ai treats this person's requests in this document (D262): the person's own choice, kept in this browser. */
  aiMode: AiMode
  status: 'idle' | 'connecting' | 'open' | 'reconnecting' | 'waiting' | 'closed'
  error: string
  /** What became of the document's file, when that closed the window (D3230). */
  fileLost?: FileLost | null
  /** Why the person is out of the document, whose text they can only copy now (D3195); on a claudia device. */
  out?: WhyOut | null
  /** Counts the changes of who may work on the document: a list shown is asked for anew; on a claudia device. */
  peopleChanges?: number
  me: { user: string; role: string; color: string }
  doc: string
  /** The branch of the history the document is on now. */
  branch: string
  revision: string | null
  people: Person[]
  presence: Record<string, { regions: Region[]; locked: boolean }>
  typing: string[]
  entries: Step[]
  chat: ChatMessage[]
  /** What has left the document (exports, prints, PDFs), oldest first; empty for a viewer, who is never sent it (D1271). */
  audit: AuditRow[]
  /** What the owners decided about Claude here, and who answers `@ai` now (E7.11); `null` for a server that does not know. */
  consent: ConsentView | null
  checkpoints: CheckpointInfo[]
  canUndo: boolean
  canRedo: boolean
  undoLabel: string
  redoLabel: string
  notice: Notice | null
  /** Every branch of the document's history: the active one, and the ones a restore left behind (E3.8). */
  branches: BranchInfo[]
  /** A restore/switch proposal waiting for everybody's answer, if one is open right now (E3.7). */
  restoreProposal: RestoreProposal | null
  /** How silence at a proposal's deadline is read: `consensus` (must actively agree) or `veto` (must object). */
  restorePolicy: 'consensus' | 'veto'
  /** The playhead, while the person looks at the document as it was; `null` in the present. */
  replay: ReplayState | null
  /** The redaction being previewed (D721): the token the views read its state with, and the places to mark. */
  preview: { plan: string; regions: Region[] } | null
  /** The names things were given since the document was loaded (`thing_renamed`), by id: a reference shows the name now. */
  renamed: Record<string, string>
  /** The thing a reference in the chat just took the view to, for the view to mark. */
  pointed: Pointed | null
  /** The way back after a jump (D1312), `null` when there is none. */
  wayBack: WayBack | null
  /** Set by `goBack`: the place the view is asked to scroll to. */
  scrollBack: ScrollBack | null
  /** What the server can make as a container (`container_types`); empty for a server that makes none (D560). */
  containerTypes: RenderType[]
  /** The definitions of the containers the document holds, by id; the text is the truth (D390). */
  containers: Record<string, ContainerDef>
  /** What the server last said of making a container's picture, by id; gone when its text changes. */
  renderOutcomes: Record<string, RenderOutcome>
  /** How often the fonts the editors draw with changed (E3.13 h): a print preview that is open lays out again. */
  fontsDrawn: number
  /** Counts the changes of the styles and of the font pins heard: what Fonts… says may have changed (E3.13 slice i). */
  fontsChanged: number
  /** How each Get of a font goes, by family, as the server tells every window (`fonts_getting`, D1802): heard while
   *  Fonts… is closed too, so that it shows the Get when it opens again. */
  fontsGetting: Record<string, FontGetting>
}

/** What `download_claudia` returns: the sealed Claudia file as base64, and what it holds (`content`, and for an owner
 * or an editor `history` and `chat`). */
export interface SealedFile {
  format: 'claudia'
  filename: string
  content_type: string
  data: string
  parts: string[]
}

export interface ProposalInfo {
  id: string
  author: string | null
  paragraph: string
  start: number
  end: number
  original: string
  /** `null` for a remark, which proposes no change. */
  replacement: string | null
  reason: string
  state: string
  outdated: boolean
}

export interface Selection {
  anchor: Pos
  focus: Pos
}

/** What others do in the text: this person's own other window is one of them. Each mark has its colour and its words. */
export interface OthersInText {
  words: MarkedWords[]
  carets: MarkedCaret[]
  previews: MarkedPreview[]
}
/** Words someone holds or has selected, or that wait for someone's (D3134): in one paragraph. */
export interface MarkedWords {
  kind: 'held' | 'selected' | 'pending'
  paragraph: string
  start: number
  end: number
  color: string
  /** What the mark says: "Held by Ana". */
  says: string
}
export interface MarkedCaret {
  key: string
  paragraph: string
  offset: number
  color: string
  name: string
}
/** What someone types in the words they hold, drawn in place of the text from `start` to `end`; `caret` counts UTF-16
 *  units of `text`. */
export interface MarkedPreview {
  key: string
  paragraph: string
  start: number
  end: number
  text: string
  caret: number
  color: string
  says: string
  name: string
}
export interface TextNotes {
  /** About the text at her caret: who holds the words, or what was lost. */
  text: string
  /** About her steps and others' that waited. */
  steps: { key: string; text: string }[]
  /** Who else wrote while the devices were apart. */
  alsoWrote: { key: string; text: string }[]
}
/** Characters that are written but not (yet) in the document, and where they go. */
export interface Unwritten {
  at: Pos
  text: string
}

export interface TextState extends BaseState {
  /** Whether the text is loaded and can be typed in; absent in a session that shows none before it is. */
  textReady?: boolean
  /** What others do in the text, for a session that does not say it by `presence`. */
  others?: OthersInText
  /** What the window says next to the text for as long as it is true, or for a few seconds. */
  textNotes?: TextNotes
  /** The document's styles, by id, in the order the server lists them (D1432). */
  styles: Record<string, StyleView>
  /** What a style property means and where a style can go: the server's `style_model` (D303, D304). */
  styleModel: StyleModel | null
  paragraphs: Paragraph[]
  lists: ListInfo[]
  schemes: SchemeInfo[]
  proposals: ProposalInfo[]
  selection: Selection | null
  /** Typed and kept back until the word ends. */
  pending: Unwritten | null
  /** On its way to the server. */
  sending: Unwritten | null
  /** The page the text is printed on (D904); `null` until loaded or for a server that does not know pages. */
  page: PageSetupData | null
  /** The bibliography of the text, in the order its entries were added (E9.15, D2183); empty for an older server. */
  bibliography: BibliographyEntry[]
  /** The floating objects, by id (a container is one): each hangs from a character of a paragraph (D179). */
  objects: Record<string, VisualObject<ParagraphAnchor>>
  /** The outlines the shapes among the objects are drawn with, by id (the server's `shapes`). */
  shapes: Record<string, TextShape>
  /** The outlines the server offers for insertion (Edit ▸ the shapes), as creates has them. */
  library: TextShape[]
  /** The object a person has selected here; this is not shared with colleagues. */
  selectedObject: string | null
  /** The container whose text is being written in its own editor, or `null`; not shared. The object menu's
   * Edit text and Enter set it, and `TextObjectLayer.vue` shows the editor. */
  editingObject: string | null
  /** The tables of the text by id (E9.32): what the objects of kind `table` point at with `ref`. */
  tables: Record<string, TableInfo>
  /** The box of a table the caret is in, or `null`; not shared with colleagues. Edit ▸ Row, Column, Sort and the
   *  other table entries are only there while it is set. */
  box: { table: string; row: string; col: string } | null
  /** The glosses her glasses left, per paragraph, with the text they were read from (E17.6): hers alone, never part
   * of the document. `glasses.ts` draws only those whose paragraph still says that text. */
  glosses: Record<string, GlossFrame>
}

/** An outline as the server sends it (`shapes`): `path` is an SVG path in a box of 100 by 100, `aspect` is width / height
 * when it must be kept. The same as creates' `ShapeDef`. */
export interface TextShape {
  format: number
  id: string
  name: string
  path: string
  aspect: number | null
  text_area: { x: number; y: number; w: number; h: number }
}
