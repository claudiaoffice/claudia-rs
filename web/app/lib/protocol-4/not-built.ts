// What a document window can ask of its session that no device does yet (E18.2, D3108). A command a person gives says so,
// with the notice; what the window reads by itself, when it opens or on every drawing, gets a harmless answer and says
// nothing, or a notice would come up that nobody asked for. A member moves out of these tables when it is built. What only
// the window of one app asks is in tables of its own (`composes-not-built.ts`).
import { NOTHING_CHECKED } from '../fonts-in-document'
import type { DocumentWindowSession } from '../window-session'

type MethodName<Session> = { [K in keyof Session]-?: NonNullable<Session[K]> extends (...args: never[]) => unknown ? K : never }[keyof Session]

/** Commands of a session, each with the answer that means "not done". */
export type NotBuiltCommands<Session> = { [K in MethodName<Session>]?: Session[K] extends ((...args: never[]) => infer A) | undefined ? Awaited<A> : never }
/** What a window reads or tells by itself, with what it is given. */
export type SilentReads<Session> = { [K in MethodName<Session>]?: Session[K] }

/** The commands of every document window that no device does yet. */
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
  exportClaudia: false,
  exportPrivateNotes: false,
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
} satisfies NotBuiltCommands<DocumentWindowSession>

/** What every document window reads or tells by itself. */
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
  setAnchorProvider: () => undefined,
  clearBack: () => undefined,
  giveSigningKey: () => Promise.resolve('unavailable' as const),
  fontsInDocument: () => Promise.resolve(NOTHING_CHECKED),
  checkFontFile: () => Promise.resolve(null),
  reportOutput: () => Promise.resolve(false),
  scrapbook: () => Promise.resolve(false as const),
  scrapbookImage: () => Promise.resolve(false as const),
  helpSearch: () => Promise.resolve(false as const),
  helpTopic: () => Promise.resolve(false as const),
} satisfies SilentReads<DocumentWindowSession>

/** The members of `Session` that the tables answer for. */
export type Answered<Session, Commands, Reads> = Pick<Session, Extract<keyof Session, keyof Commands | keyof Reads>>

/** Gives `session` the members of the tables: a command says that it is not built, a read says nothing. */
export function answerNotBuilt(session: { notBuilt(): void }, commands: Readonly<Record<string, unknown>>, reads: object): void {
  const saying = Object.entries(commands).map(([name, answer]) => [
    name,
    () => {
      session.notBuilt()
      return Promise.resolve(answer)
    },
  ])
  Object.assign(session, Object.fromEntries(saying), reads)
}

/** A session that does nothing yet but say so: the session of a document window extends it with what is built. */
export abstract class NotBuiltYet {
  /** Tell the person that what she asked for is not in this build yet. */
  abstract notBuilt(): void

  constructor() {
    answerNotBuilt(this, NOT_BUILT_COMMANDS, SILENT_READS)
  }
}

/** `NotBuiltYet`, with the members its tables give it. */
export const NotBuiltSession = NotBuiltYet as abstract new () => NotBuiltYet & Answered<DocumentWindowSession, typeof NOT_BUILT_COMMANDS, typeof SILENT_READS>
