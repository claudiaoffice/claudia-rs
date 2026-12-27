// What a composes window can ask of its session that no device does yet (E18.2). A command a person gives says so, with
// the notice; what the window reads by itself, when it opens or on every drawing, gets a harmless answer and says
// nothing, or a notice would come up that nobody asked for. A member moves out of these tables when it is built.
import { NOTHING_CHECKED } from '../fonts-in-document'
import type { ComposesWindowSession } from '../window-session'

type Session = ComposesWindowSession
type MethodName = { [K in keyof Session]-?: NonNullable<Session[K]> extends (...args: never[]) => unknown ? K : never }[keyof Session]
type Answer<K extends MethodName> = Awaited<ReturnType<NonNullable<Session[K]>>>

/** The commands, each with the answer that means "not done". */
export const NOT_BUILT_COMMANDS = {
  // history, chat and redaction
  undo: false,
  redo: false,
  saveCheckpoint: false,
  say: false,
  setAiConsent: false,
  setAiMode: undefined,
  startReplay: undefined,
  replayStep: undefined,
  replayGo: undefined,
  setReplayFilter: undefined,
  setReplayFollow: undefined,
  setReplayDifferences: undefined,
  proposeRestoreStep: false,
  proposeRestore: false,
  proposeSwitch: false,
  answerRestore: false,
  withdrawRestore: false,
  discardSideHistory: false,
  setRestorePolicy: false,
  previewRedaction: undefined,
  redact: false,
  // files, fonts, help, scrapbook, people
  downloadClaudia: false,
  exportOffice: false,
  exportClaudia: false,
  exportPrivateNotes: false,
  openPrintPreview: undefined,
  getFonts: false,
  replaceFont: false,
  useThisVersion: false,
  keepServerFonts: false,
  addFont: false,
  addFontToServer: null,
  changeScrapbook: false,
  newRecoveryKey: null,
  nameUnnamed: 0,
  goToThing: undefined,
  goBack: undefined,
  // styles, lists, sections
  setStyle: false,
  changeStyle: false,
  renameStyle: false,
  deviateStyle: false,
  deleteStyle: false,
  hideStyle: false,
  setRole: false,
  replacePalette: false,
  setStyleNumbering: false,
  setHeadingLevel: false,
  setPage: false,
  applyObjectStyle: false,
  deviateObjectStyle: false,
  makeList: false,
  continueList: false,
  startAt: false,
  indent: false,
  numberHeadings: false,
  newScheme: null,
  changeScheme: false,
  resetScheme: false,
  removeScheme: false,
  moveSection: false,
  changeHeadingLevel: false,
  addParagraphAfter: null,
  insertContents: false,
  setContents: false,
  removeContents: false,
  // references, languages, glasses
  insertReference: false,
  insertCitation: false,
  setFieldShow: false,
  addBibliographyEntry: null,
  renameBibliographyEntry: false,
  setLanguage: false,
  setParagraphLanguage: false,
  setWordsLanguage: false,
  takeGlossAction: false,
  wearGlasses: false,
  dismissGloss: false,
  // objects, tables, search and replace, proposals
  nameAndDescribe: false,
  addContainer: null,
  addImage: null,
  addTextBox: null,
  addShape: null,
  setContainerSource: false,
  writeWords: false,
  setWrap: false,
  cycleWrap: null,
  moveObject: false,
  resizeObject: false,
  rotateObject: false,
  removeObject: false,
  addTable: null,
  setBox: false,
  insertRows: false,
  deleteRows: false,
  insertColumns: false,
  deleteColumns: false,
  sortRows: false,
  setTableOptions: false,
  setColumn: false,
  mergeCells: false,
  splitCell: false,
  removeTable: false,
  searchReplace: false,
  accept: false,
  reject: false,
} satisfies { [K in MethodName]?: Answer<K> }

/** What the window reads or tells by itself, with what it is given. */
export const SILENT_READS = {
  replayItems: () => [],
  replayIndex: () => -1,
  endReplay: () => Promise.resolve(),
  peekBranch: () => Promise.resolve(false as const),
  planRedaction: () => Promise.resolve(''),
  endPreview: () => Promise.resolve(),
  redactionRangePart: () => null,
  nameOf: () => undefined,
  isGone: () => false,
  thingsToReference: () => Promise.resolve([]),
  unnamedInView: () => Promise.resolve(0),
  thingToReference: () => Promise.resolve(null),
  thingDetails: () => Promise.resolve(false as const),
  setAnchorProvider: () => undefined,
  setSightProvider: () => undefined,
  clearBack: () => undefined,
  giveSigningKey: () => Promise.resolve('unavailable' as const),
  fontsInDocument: () => Promise.resolve(NOTHING_CHECKED),
  checkFontFile: () => Promise.resolve(null),
  exportDescriptions: () => Promise.resolve(0),
  reportOutput: () => Promise.resolve(false),
  closePrintPreview: () => undefined,
  scrapbook: () => Promise.resolve(false as const),
  scrapbookImage: () => Promise.resolve(false as const),
  helpSearch: () => Promise.resolve(false as const),
  helpTopic: () => Promise.resolve(false as const),
  styleViews: () => [],
  uses: () => ({}),
  checkCss: () => Promise.resolve(null),
  bodies: () => [],
  styleDeletion: () => Promise.resolve(null),
  canContinue: () => false,
  currentItem: () => null,
  currentScheme: () => null,
  sections: () => [],
  sectionWriters: () => new Map<string, string[]>(),
  levelStyleOf: () => null,
  currentContents: () => null,
  referenceTargets: () => Promise.resolve([]),
  referenceAt: () => null,
  paragraphLanguage: () => null,
  wordsLanguage: () => null,
  glassesState: () => Promise.resolve(false as const),
  glossAlternatives: () => Promise.resolve([]),
  objectsIn: () => [],
  placeOf: () => null,
  selectObject: () => Promise.resolve(),
  selectedByOthers: () => [],
  stackPlace: () => null,
  focusBox: () => undefined,
  boxTable: () => null,
  printTables: () => Promise.resolve([]),
  searchFind: () => Promise.resolve(null),
  searchPreview: () => Promise.resolve(null),
  // words are drawn in the text as they are typed: none wait to be selected, and nothing pasted becomes a container
  selectOnceSent: () => undefined,
  pasteFence: () => Promise.resolve(null),
  // Tab is the browser's outside a list
  tab: () => false,
} satisfies { [K in MethodName]?: Session[K] }

/** The members the tables answer for. */
export type NotBuilt = Pick<Session, keyof typeof NOT_BUILT_COMMANDS | keyof typeof SILENT_READS>

/** A session that does nothing yet but say so: the session of a window extends it with what is built. */
export abstract class NotBuiltYet {
  /** Tell the person that what she asked for is not in this build yet. */
  abstract notBuilt(): void

  constructor() {
    const commands = Object.entries(NOT_BUILT_COMMANDS).map(([name, answer]) => [
      name,
      () => {
        this.notBuilt()
        return Promise.resolve(answer)
      },
    ])
    Object.assign(this, Object.fromEntries(commands), SILENT_READS)
  }
}

/** `NotBuiltYet`, with the members its tables give it. */
export const NotBuiltSession = NotBuiltYet as abstract new () => NotBuiltYet & NotBuilt

/** The actions of the menus and keys that a device session does (`menus.generated.ts`). Every other one says that it
 *  is not in this build yet, before any dialog of its own opens. */
export const BUILT_ACTIONS: ReadonlySet<string> = new Set([
  'file.new',
  'file.open',
  'file.open-file',
  'file.close',
  'file.manage.share',
  'file.manage.send',
  'edit.copy',
  'edit.cut',
  'edit.paste',
  'edit.paste-as-plain',
  'edit.nonbreaking-hyphen',
  'view.panel',
  'view.page',
  'view.dark',
  'config.language.en',
  'config.language.de',
  'config.shortcuts',
  'help.about',
])
