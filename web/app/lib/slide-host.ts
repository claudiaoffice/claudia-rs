// What the slide on screen (`SlideCanvas.vue`) needs of a session (E6.31, D1473): a slide is the same page of objects in
// creates and in computes, so one canvas draws both. Creates' `SlideSession` and computes' `Session` implement it; what
// only creates has (holding an object to the grid, the agenda, the markers of lists, writing a fenced block as a
// container) and what only computes has (the figure of a chart) is optional, and the canvas leaves it out where a
// session does not bring it.
import type { BaseSession, BaseState } from './base-session'
import type { ChartFigures } from './charts'
import type { ContentsEntry } from './contents'
import type { Frame } from './geometry'
import type { Axis, Edge, Measure, Move, Reframe, Resize } from './arrange'
import type { Shown } from './references'
import type { Call, WireData } from './protocol'
import type { ClippedTree } from './object-clipboard'
import type { Anchor, Other, SlideAnchor, StyleDef, StyleModel, StyleTarget, VisualObject } from './objects'
import type { CssEdit } from './style-css'

/** An object on a slide: the shared body and where on its slide it sits (D177). */
export type SlideObject = VisualObject<SlideAnchor>
/** An outline: `path` is an SVG path in a box of 100 by 100; `aspect` is width / height when it must be kept. */
export interface ShapeDef {
  format: number
  id: string
  name: string
  path: string
  aspect: number | null
  text_area: { x: number; y: number; w: number; h: number }
}

/** What the canvas reads of a session's state. */
export interface SlideHostState extends BaseState {
  /** The slide on screen (`''`: none). */
  activeSlide: string
  /** The objects selected on it, in the order they were chosen (D1745); empty: nothing. */
  selection: string[]
  /** The one object selected, or `null`: nothing, or several (only `SlideActions` sets it, with `selection`). */
  selected: string | null
  /** The objects of the document by id; the canvas draws those of the slide on screen (`slideObjects`). */
  objects: Record<string, VisualObject<Anchor>>
  /** The outlines the document has taken in, by id. */
  shapes: Record<string, ShapeDef>
  styles: Record<string, StyleDef>
  styleModel: StyleModel | null
  /** What the references in the words of each object read as, by object id (step H; none in a workbook). */
  referenced: Record<string, Shown[]>
}

/** A picture from a file, as `addImage` takes it. */
export interface PictureImport {
  data: string
  alt: string
  sourceName: string
  sourcePath: string | null
  decorative?: boolean
  fit?: boolean
}

export interface SlideHost
  extends Pick<
    BaseSession<SlideHostState>,
    | 'tellLookOnly'
    | 'notice'
    | 'nameOf'
    | 'renameThing'
    | 'readOnly'
    | 'rotateObject'
    | 'restackObjects'
    | 'reorderObjects'
    | 'freeName'
    | 'dropObject'
    | 'takeOutObject'
    | 'undo'
    | 'stackPlace'
    | 'removeObject'
    | 'removeObjects'
    | 'clearBack'
    | 'writeWords'
    | 'setContainerSource'
    | 'styleViews'
    | 'bodies'
    | 'changeStyle'
    | 'renameStyle'
    | 'checkCss'
    | 'setRole'
    | 'thingDetails'
    | 'nameAndDescribe'
  > {
  readonly state: SlideHostState
  /** The objects of a slide, the one in front last. */
  slideObjects(slide: string): SlideObject[]
  /** What the layout of a slide shows beneath it, back to front (creates, D1546); a workbook's slides have no layout. */
  underOf?(slide: string): SlideObject[]
  /** Is this an object of the layout of the slide shown, seen on it (creates, E10.5)? Changing it there is offered. */
  fromLayout?(id: string): boolean
  /** The placeholder of its layout an object of a slide fills (creates, D1531): its words are the hint of an empty box. */
  placeholderOf?(id: string): SlideObject | undefined
  /** The content area of a slide (creates, D2509): the box around the placeholders of its layout; `null` for a layout
   *  without any. */
  contentAreaOf?(slide: string): Frame | null
  /** The objects of a slide that colleagues have selected. */
  selectedByOthers(slide: string): Other[]
  /** Select an object on the slide on screen (`null`: nothing), shown to the others and held. */
  select(id: string | null): Promise<void>
  /** Select these objects of the slide on screen, held as one (D1745); `[]`: nothing. */
  selectMany(ids: readonly string[]): Promise<void>
  /** Add an object to the selection, or take it out if it is in it (Shift and a press, D1745). */
  toggle(id: string): Promise<void>
  move(id: string, x: number, y: number): Promise<boolean>
  /** Move several objects as one step in the history (D1745). */
  moveMany(moves: readonly { id: string; x: number; y: number }[]): Promise<boolean>
  /** Make a group of these objects and select it (D1747); its id, or `null` after the session told why not. */
  group(ids: readonly string[]): Promise<string | null>
  /** Let a group go and select its members (D1747). */
  ungroup(id: string): Promise<boolean>
  /** Put copied objects on the slide shown, in front of everything, and select them (D1751). */
  paste(objects: readonly ClippedTree[]): Promise<string[] | null>
  resize(id: string, frame: Frame): Promise<boolean>
  /** Put a picture on the slide on screen, in `frame`; its id, or `null` after telling why not. */
  addImage(picture: PictureImport, frame: Frame): Promise<string | null>
  applyStyle(targets: StyleTarget[], style: string, slot: string): Promise<boolean>
  deviateStyle(parent: string, targets: StyleTarget[], slot: string, edit: CssEdit): Promise<boolean>
  // creates only
  /** Align several objects as one step named for `edge` (E10.37); refused whole if somebody else holds one (D2501). */
  alignMany?(moves: readonly Move[], edge: Edge): Promise<boolean>
  /** Space several objects out along `axis`, evenly (`gap` null) or `gap` apart, as one step (D2503). */
  distributeMany?(moves: readonly Move[], axis: Axis, gap: number | null): Promise<boolean>
  /** Make several objects the same width, height or size as one step (D2504). */
  sizeMany?(sizes: readonly Resize[], measure: Measure): Promise<boolean>
  /** Stack a row of objects edge to edge as one step, `row` holding every one of them (D2505). */
  stackMany?(row: readonly Move[], axis: Axis): Promise<boolean>
  /** Dock several objects to the anchor as one step (D2506). */
  dockMany?(moves: readonly Move[], axis: Axis): Promise<boolean>
  /** Swap two objects as one step (D2508). */
  swapMany?(moves: readonly Move[]): Promise<boolean>
  /** Fill several objects up to the anchor as one step (D2507). */
  fillMany?(frames: readonly Reframe[], axis: Axis): Promise<boolean>
  /** Stretch several objects to the anchor's far edge as one step (D2507). */
  stretchMany?(frames: readonly Reframe[], axis: Axis): Promise<boolean>
  markOf?(id: string): { marker: string; indent: number } | null
  agendaOf?(id: string): ContentsEntry[] | null
  setSnap?(id: string, snap: boolean): Promise<boolean>
  fenceToContainer?(id: string, words: string): Promise<string | null>
  // computes only: what draws a chart on a slide (E6.31, D1475)
  readonly figures?: ChartFigures
}

/** Is `object` on a slide? (A workbook's objects hang at cells too.) */
export function isOnSlide(object: VisualObject<Anchor> | undefined): object is SlideObject {
  return object?.anchor.kind === 'slide'
}

/** What a session lends its slide actions: where it keeps the slide shown and the selection, and its own requests. */
export interface SlidePort {
  readonly state: {
    activeSlide: string
    selection: string[]
    selected: string | null
    objects: Record<string, VisualObject<Anchor>>
    order: Record<string, string[]>
  }
  write(...call: Call): Promise<WireData | false>
  /** lock the objects selected, or unlock (`[]`); false when a colleague holds one (`BaseSession.lockObjects`) */
  lockObjects(ids: readonly string[], holder?: string): Promise<boolean>
  /** `write`, for a change whose answer nobody needs: did it happen? */
  changed(...call: Call): Promise<boolean>
}

/** What creates and computes do the same way on a slide (D1473): show one, select an object on it (shown to the others
 * and held, so that nobody changes it under my hands; a colleague who holds it first keeps it), move, resize and put
 * an object there. Each session has one and answers `SlideHost` with it. */
export class SlideActions {
  constructor(private readonly port: SlidePort) {}

  /** Show a slide (`''`: none) with nothing selected on it. */
  async show(slide: string): Promise<void> {
    if (slide === this.port.state.activeSlide) return
    await this.select(null)
    this.port.state.activeSlide = slide
  }

  async select(id: string | null): Promise<void> {
    return this.selectMany(id === null ? [] : [id])
  }

  /** Select these objects, held as one; a colleague who holds one of them first keeps it, and then none is selected. */
  async selectMany(ids: readonly string[]): Promise<void> {
    const s = this.port.state
    const chosen = [...new Set(ids)]
    if (sameIds(chosen, s.selection)) return
    this.choose(chosen)
    const locked = await this.port.lockObjects(chosen, chosen.length === 0 ? undefined : s.activeSlide)
    if (!locked && sameIds(s.selection, chosen)) this.choose([])
  }

  async toggle(id: string): Promise<void> {
    const now = this.port.state.selection
    return this.selectMany(now.includes(id) ? now.filter((x) => x !== id) : [...now, id])
  }

  /** Objects of the selection went (somebody removed them): they are let go of, the rest stays held. */
  async gone(removed: readonly string[]): Promise<void> {
    const now = this.port.state.selection
    const left = now.filter((id) => !removed.includes(id))
    if (left.length === now.length) return
    this.choose(left)
    await this.port.lockObjects(left)
  }

  /** After loading again: what is no longer there is no longer selected (the server let go of every hold already). */
  forgetGone(): void {
    const s = this.port.state
    const left = s.selection.filter((id) => s.objects[id])
    if (left.length !== s.selection.length) this.choose(left)
  }

  /** The selection, and the one selected object it means (`null` for none or several): the only place both are set. */
  private choose(ids: string[]): void {
    const s = this.port.state
    s.selection = ids
    s.selected = ids.length === 1 ? ids[0]! : null
  }

  async move(id: string, x: number, y: number): Promise<boolean> {
    return this.port.changed('move_object', { id, x, y })
  }

  async group(ids: readonly string[]): Promise<string | null> {
    const done = await this.port.write('group_objects', { ids: [...ids] })
    if (done === false) return null
    await this.select(done.group)
    return done.group
  }

  async paste(objects: readonly ClippedTree[]): Promise<string[] | null> {
    const done = await this.port.write('paste_objects', { objects: [...objects], holder: this.port.state.activeSlide })
    if (done === false) return null
    await this.selectMany(done.objects)
    return done.objects
  }

  async ungroup(id: string): Promise<boolean> {
    const members = [...(this.port.state.order[id] ?? [])]
    if (!(await this.port.changed('ungroup_object', { id }))) return false
    await this.selectMany(members)
    return true
  }

  async moveMany(moves: readonly { id: string; x: number; y: number }[]): Promise<boolean> {
    return this.port.changed('move_objects', { moves: moves.map(({ id, x, y }) => ({ id, x, y })) })
  }

  /** Align the objects at `edge` as one step (E10.37); refused whole if somebody else holds one (D2501). */
  async alignMany(moves: readonly Move[], edge: Edge): Promise<boolean> {
    return this.port.changed('align_objects', { moves: wireMoves(moves), edge })
  }

  /** Space the objects out along `axis`, evenly (`gap` null) or `gap` apart, as one step (D2503). */
  async distributeMany(moves: readonly Move[], axis: Axis, gap: number | null): Promise<boolean> {
    const spaced = wireMoves(moves)
    return this.port.changed('distribute_objects', gap === null ? { moves: spaced, axis } : { moves: spaced, axis, gap })
  }

  /** Make the objects the same width, height or size as one step (D2504). */
  async sizeMany(sizes: readonly Resize[], measure: Measure): Promise<boolean> {
    return this.port.changed('size_objects', { sizes: sizes.map(({ id, w, h }) => ({ id, w, h })), measure })
  }

  /** Stack the objects edge to edge along `axis` as one step (D2505): `row` is every object of the row. */
  async stackMany(row: readonly Move[], axis: Axis): Promise<boolean> {
    return this.port.changed('stack_objects', { moves: wireMoves(row), axis })
  }

  /** Dock the objects to the anchor along `axis` as one step (D2506). */
  async dockMany(moves: readonly Move[], axis: Axis): Promise<boolean> {
    return this.port.changed('dock_objects', { moves: wireMoves(moves), axis })
  }

  /** Swap two objects as one step (D2508). */
  async swapMany(moves: readonly Move[]): Promise<boolean> {
    return this.port.changed('swap_objects', { moves: wireMoves(moves) })
  }

  /** Fill the objects up to the anchor along `axis` as one step (D2507). */
  async fillMany(frames: readonly Reframe[], axis: Axis): Promise<boolean> {
    return this.port.changed('fill_objects', { frames: wireFrames(frames), axis })
  }

  /** Stretch the objects to the anchor's far edge along `axis` as one step (D2507). */
  async stretchMany(frames: readonly Reframe[], axis: Axis): Promise<boolean> {
    return this.port.changed('stretch_objects', { frames: wireFrames(frames), axis })
  }

  async resize(id: string, frame: Frame): Promise<boolean> {
    return this.port.changed('resize_object', { id, ...frame })
  }

  /** Put a text box (`{kind: 'text'}`, with its `text` if any) or a shape (`{kind: 'shape', shape}`) on the slide
   * shown, in `frame`, and select it; its id, or `null` after the session told why not. */
  async insert(params: { kind: 'text'; text?: string } | { kind: 'shape'; shape: string }, frame: Frame): Promise<string | null> {
    const done = await this.port.write('add_object', { slide: this.port.state.activeSlide, ...params, ...frame })
    if (done === false) return null
    await this.select(done.object)
    return done.object
  }
}

/** The same ids in the same order. */
function sameIds(a: readonly string[], b: readonly string[]): boolean {
  return a.length === b.length && a.every((id, i) => id === b[i])
}

/** The moves as the server takes them: each object's id and the new place of its anchor, nothing else. */
function wireMoves(moves: readonly Move[]): { id: string; x: number; y: number }[] {
  return moves.map(({ id, x, y }) => ({ id, x, y }))
}

/** The new frames as `fill_objects` and `stretch_objects` take them. */
function wireFrames(frames: readonly Reframe[]): Reframe[] {
  return frames.map(({ id, x, y, w, h }) => ({ id, x, y, w, h }))
}
