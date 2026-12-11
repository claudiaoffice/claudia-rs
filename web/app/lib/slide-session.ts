// One person's view of one presentation (creates): the slides, their objects and the shapes, kept up to date from the
// server's events. What every document has in common (connection, history, chat, people, undo) is in BaseSession.
import type { Call, EventName, LinkLike, MethodName, Region, WireData } from './protocol'
import { parseFence } from './containers'
import { holderOf, firstFocus } from './replay'
import type { Thing } from './chat-references'
import { BaseSession, type BaseState, type SessionOptions } from './base-session'
import { translate as t } from './i18n'
import type { Frame } from './geometry'
import { contentArea, type Axis, type Edge, type Measure, type Move, type Reframe, type Resize } from './arrange'
import { outlineBox } from './turning'
import type { ImageAsset } from './images'
import type { ClippedTree } from './object-clipboard'
import { othersOn, slideFrame, stackOrder, type ObjectsEvent, type SlideAnchor, type Other, type PaletteEvent, type StyleDef, type StyleModel, type StyleTarget } from './objects'
import type { CssEdit } from './style-css'
import type { PrintSetupData } from '@claudia/layout'
import { pointOf, type Label } from './paragraphs'
import type { ChangePreview, TemplateFile, TemplateNote } from './template-change'
import type { ListInfo, SchemeInfo } from './numbering'
import type { ContentsEntry } from './contents'
import type { ReferenceTarget, RefField, Show, Shown } from './references'
import { SlideActions, type PictureImport, type ShapeDef, type SlideHost, type SlideObject } from './slide-host'
import { drawnObjects } from './groups'
import { offerOf, type Offer } from './layout-offer'
import type { Preview } from './layout-preview'
import { canBePlaceholder, freePurpose, isBuiltIn, nameRefused, purposeOf, purposeRefused, type LayoutInfo, type PlaceholderKind } from './layout-editor'

// `ImageAsset`/`ImageImport` moved to `./images` (shared with computes' `session.ts`, E6.17); re-exported here
// so existing imports of them from this module keep working.
export type { ImageAsset, ImageImport } from './images'
export type { ColourRole, ObjectBody, PaletteEvent, Reading, SlideAnchor, StyleDef, VisualObject } from './objects'

// One thing on a slide is the shared `ObjectBody` plus a `SlideAnchor` (E10.16, D177): read its place with
// `slideFrame(obj)`, not `obj.x`. Computes' slides have the same objects (`slide-host.ts`, D1473).
export type { ShapeDef, SlideObject } from './slide-host'

export interface SlideInfo {
  id: string
  objects: number
  /** The slide's name in the document's one namespace (D550); `''` for one that has none yet. */
  name?: string
}
export interface SlideState extends BaseState {
  slides: SlideInfo[]
  activeSlide: string
  objects: Record<string, SlideObject>
  library: ShapeDef[] // what the server offers for insertion
  shapes: Record<string, ShapeDef> // what this document has taken in, by id
  styles: Record<string, StyleDef>
  /** The speaker notes of the slides, Markdown, by slide; a slide without any is not here (D342). */
  notes: Record<string, string>
  /** The planned time of the slides in whole seconds, by slide; a slide without one is not here (D343). */
  times: Record<string, number>
  /** What a style property means and where a style can go: the server's `style_model` (D303, D304). */
  styleModel: StyleModel | null
  /** The objects selected, and the one of them when there is exactly one (D1745). */
  selection: string[]
  selected: string | null
  /** How the presentation is printed (D917): layout and page; `null` for a server that does not know printing. */
  printSetup: PrintSetupData | null
  /** The lists the words of text boxes may be items of, and how they are drawn (E9.21, E9.22). */
  lists: ListInfo[]
  schemes: SchemeInfo[]
  /** What is drawn before the words of an object that is a list item or a numbered title, by object id: the server
   *  counts across the boxes of all slides, in reading order. */
  labels: Record<string, Label>
  /** The lines of every agenda (E9.31), by object id: derived by the server from the slide titles. */
  agendas: Record<string, ContentsEntry[]>
  /** What the references in the words of each object read as, by object id (step H). */
  referenced: Record<string, Shown[]>
  /** The layout each slide follows, by slide (E10.4); its objects are in `objects` and `order` under the layout's id,
   *  as the objects of a slide are under the slide's, and are drawn beneath the slide (D1546). */
  layoutOf: Record<string, string>
  /** The layouts of the presentation in the order a person sees them (E10.27); `[]` from a server without them. */
  layouts: LayoutInfo[]
  /** The layout open in the editor in place of a slide, and the slide it was opened from (E10.27): the canvas shows the
   *  layout (`activeSlide` is its id while it is open, D1545); `null` when a slide is shown. */
  editing: { layout: string; from: string } | null
}

/** One slide as the server's `slide` read gives it; an older server sends neither `layout` nor `under`. */
interface SlideRead {
  objects: SlideObject[]
  notes?: string
  seconds?: number | null
  layout?: string
  /** What the layout of the slide shows beneath it, back to front, without its placeholders (D1546). */
  under?: SlideObject[]
}

export class SlideSession extends BaseSession<SlideState> implements SlideHost {
  /** Showing a slide, and selecting, moving and putting objects on it, as computes does (D1473). */
  private readonly slide = new SlideActions({
    state: this.state,
    write: (...call) => this.write(...call),
    lockObjects: (ids, holder) => this.lockObjects(ids, holder),
    changed: (...call) => this.changed(...call),
  })

  constructor(makeLink: () => LinkLike, options: SessionOptions = {}) {
    super(makeLink, options, {
      slides: [],
      activeSlide: '',
      library: [],
      notes: {},
      times: {},
      styleModel: null,
      selection: [],
      selected: null,
      printSetup: null,
      lists: [],
      schemes: [],
      labels: {},
      agendas: {},
      referenced: {},
      layoutOf: {},
      layouts: [],
      editing: null,
    })
  }

  // ------------------------------------------------------------------------------ loading
  protected async loadApp() {
    const link = this.need()
    const s = this.state
    const [slides, shapes, images, styles, palette, styleModel] = await Promise.all([
      link.request<SlideInfo[]>('slides'),
      link.request<{ library: ShapeDef[]; document: ShapeDef[] }>('shapes'),
      link.request<ImageAsset[]>('images'),
      link.request<StyleDef[]>('styles'),
      link.request<PaletteEvent>('palette'),
      link.request<StyleModel>('style_model'),
    ])
    const loaded = await Promise.all(
      slides.map((slide) => link.request<SlideRead>('slide', { slide: slide.id })),
    )
    // an older server knows neither: the preview then starts from slide-sized pages and offers no language; nor lists
    const [printSetup, language, numbering, contents, fields, layouts] = await Promise.all([
      link.request<PrintSetupData>('print_setup').catch(() => null),
      link
        .request<{ language: string | null }>('language')
        .then((a) => a.language)
        .catch(() => undefined),
      link.request<{ lists: ListInfo[]; schemes: SchemeInfo[]; labels: Record<string, Label> }>('lists').catch(() => null),
      link.request<{ entries: Record<string, ContentsEntry[]> }>('contents').catch(() => null),
      link.request<{ fields: Record<string, Shown[]> }>('fields').catch(() => null),
      link.request<LayoutInfo[]>('layouts').catch(() => [] as LayoutInfo[]),
    ])
    s.printSetup = printSetup
    s.language = language
    s.lists = numbering?.lists ?? []
    s.schemes = numbering?.schemes ?? []
    s.labels = numbering?.labels ?? {}
    s.agendas = contents?.entries ?? {}
    s.referenced = fields?.fields ?? {}
    s.objects = {}
    s.order = {}
    s.notes = {}
    s.times = {}
    s.layoutOf = {}
    slides.forEach((slide, i) => {
      // an older server sends neither: no notes and no times, as for a slide that has none
      if (loaded[i]!.notes) s.notes[slide.id] = loaded[i]!.notes!
      if (typeof loaded[i]!.seconds === 'number') s.times[slide.id] = loaded[i]!.seconds!
      s.order[slide.id] = loaded[i]!.objects.map((o) => o.id)
      for (const o of loaded[i]!.objects) s.objects[o.id] = o
      this.takeUnder(slide.id, loaded[i]!)
    })
    s.slides = slides
    s.layouts = layouts
    // every layout a slide follows, with its placeholders (an empty box shows its placeholder's words as the hint), and
    // the one open in the editor; a layout that went closes the editor
    if (s.editing && !layouts.some((l) => l.id === s.editing!.layout)) s.editing = null
    const wanted = new Set([...Object.values(s.layoutOf), ...(s.editing ? [s.editing.layout] : [])])
    await Promise.all([...wanted].map((layout) => this.loadLayout(layout)))
    s.library = shapes.library
    s.shapes = Object.fromEntries(shapes.document.map((d) => [d.id, d]))
    s.images = Object.fromEntries(images.map((x) => [x.id, x]))
    s.styles = Object.fromEntries(styles.map((x) => [x.id, x]))
    s.palette = palette
    s.styleModel = styleModel
    if (s.editing) s.activeSlide = s.editing.layout
    else if (!slides.some((x) => x.id === s.activeSlide)) s.activeSlide = slides[0]?.id ?? ''
    this.slide.forgetGone()
  }

  // -- references in the chat (E5.20, D551)
  protected override things(): Thing[] {
    const s = this.state
    const out: Thing[] = []
    for (const slide of s.slides) if (slide.name) out.push({ id: slide.id, name: s.renamed[slide.id] ?? slide.name, kind: 'slide' })
    const onSlide = new Set(s.slides.map((x) => x.id)) // the objects of a layout are not things of the presentation
    for (const o of Object.values(s.objects)) if (o.name && onSlide.has(o.anchor.holder)) out.push({ id: o.id, name: s.renamed[o.id] ?? o.name, kind: o.kind })
    return out
  }
  protected override async inView(): Promise<Thing[]> {
    const here = this.state.activeSlide
    return this.things().filter((t) => this.holderOf(t.id) === here)
  }
  override async unnamedInView(): Promise<number> {
    const s = this.state
    const slide = s.slides.find((x) => x.id === s.activeSlide)
    return this.slideObjects(s.activeSlide).filter((o) => !o.name).length + (slide && !slide.name ? 1 : 0)
  }
  protected override tracksThings(): boolean {
    return true
  }
  protected override holderOf(id: string): string | null {
    const s = this.state
    if (s.slides.some((x) => x.id === id)) return id
    return s.objects[id]?.anchor.holder ?? null
  }
  protected override currentHolder(): string | null {
    return this.state.activeSlide || null
  }
  protected override showHolder(id: string): void {
    if (this.state.slides.some((x) => x.id === id)) this.state.activeSlide = id
  }

  /** A step of the replay is shown on the slide it touched (D551). */
  protected override followReplay(focus: Region[]): void {
    const slide = holderOf(firstFocus(focus))
    if (slide && this.state.slides.some((x) => x.id === slide)) this.state.activeSlide = slide
  }

  /** The objects of a slide, the one in front last: the order they are painted in. */
  slideObjects(slide: string): SlideObject[] {
    return drawnObjects<SlideAnchor>(this.state as never, slide) as SlideObject[] // a group as its members (D1746)
  }

  /** What the layout of a slide shows beneath it, back to front: everything on the layout but its placeholders, which
   *  are only places to fill (D1546). */
  underOf(slide: string): SlideObject[] {
    const layout = this.state.layoutOf[slide]
    return layout ? this.slideObjects(layout).filter((o) => !o.anchor.purpose) : []
  }

  /** Everything drawn for a slide, back to front: what lies under it, then its own objects. The show and print draw
   *  this; the canvas draws the two apart, since only the slide's own objects are touched there. */
  paintedObjects(slide: string): SlideObject[] {
    return [...this.underOf(slide), ...this.slideObjects(slide)]
  }

  /** The content area of a slide (D2509): the box around the outlines of the placeholders of its layout, the margins
   *  its template gives; `null` for a layout without any (the basic one). */
  contentAreaOf(slide: string): Frame | null {
    const layout = this.state.layoutOf[slide]
    const placeholders = layout ? this.slideObjects(layout).filter((o) => o.anchor.purpose) : []
    return contentArea(placeholders.map((o) => outlineBox(slideFrame(o), o.rotation)))
  }

  /** The placeholder of its layout an object of a slide fills (D1531), or `undefined` for a free one. */
  placeholderOf(id: string): SlideObject | undefined {
    const bound = this.state.objects[id]?.anchor.bound_to_placeholder
    return bound ? this.state.objects[bound] : undefined
  }

  /** Read one layout whole, with its placeholders, into `objects` and `order` (front first, D1740). A server that does
   *  not know the read keeps what the `slide` read gave (false). */
  private async loadLayout(layout: string): Promise<boolean> {
    const read = await this.need()
      .request<{ objects: SlideObject[] }>('layout', { layout })
      .catch(() => null)
    if (!read) return false
    for (const o of read.objects) this.state.objects[o.id] = o
    this.state.order[layout] = read.objects.map((o) => o.id) // front first, as a slide is read
    return true
  }

  // ------------------------------------------------------------------------------ the layout editor (E10.27)
  /** The layout being edited, as the `layouts` read says it. */
  editedLayout(): LayoutInfo | undefined {
    const editing = this.state.editing
    return editing ? this.state.layouts.find((l) => l.id === editing.layout) : undefined
  }

  /** Open a layout in the editor in place of the slide shown: by default the layout of that slide. A built-in one is
   *  not opened (`builtin`: the page says why and offers New layout…). */
  async editLayout(layout?: string): Promise<'editing' | 'builtin' | 'none'> {
    const s = this.state
    const from = s.editing?.from ?? s.activeSlide
    const id = layout ?? s.layoutOf[from]
    const info = s.layouts.find((l) => l.id === id)
    if (!id || !info) return 'none'
    if (isBuiltIn(info)) return 'builtin'
    if (!s.order[id]) await this.loadLayout(id)
    await this.slide.select(null)
    s.editing = { layout: id, from }
    s.activeSlide = id
    await this.lockObjects([]) // the others see me on the layout (D1547)
    return 'editing'
  }

  /** The layout New layout… copies: `chosen` (a built-in one chosen in the strip), else the one being edited, else the
   *  one the slide shown follows. */
  layoutToCopy(chosen?: string): LayoutInfo | undefined {
    const s = this.state
    const id = chosen ?? s.editing?.layout ?? s.layoutOf[s.activeSlide]
    return s.layouts.find((l) => l.id === id)
  }

  /** New layout…: a copy of `layoutToCopy` named `name`, for `purpose`, opened in the editor; no slide follows it (the
   *  slide shown keeps its own). A name another layout has is refused here, unasked (the dialog says why). */
  async newLayout(name: string, purpose: string, chosen?: string): Promise<boolean> {
    const s = this.state
    const from = this.layoutToCopy(chosen)
    if (!from || nameRefused(name, s.layouts)) return false
    const done = await this.write('new_layout', { copy_of: from.id, name: name.trim(), purpose: purpose.trim() })
    if (done === false) return false
    s.layouts = await this.need().request<LayoutInfo[]>('layouts')
    return (await this.editLayout(done.layout as string)) === 'editing'
  }

  // ------------------------------------------------------------------------------ the layout chip (E10.5)
  /** Put the slide shown on `layout`: its boxes follow the placeholders with the same purpose, it gets an empty box in
   *  each placeholder it has nothing in, and an empty box the new layout has no place for goes (one step). Not while
   *  a layout is open in the editor, and not for a layout the presentation does not have. */
  async chooseLayout(layout: string): Promise<boolean> {
    const s = this.state
    if (s.editing || !s.activeSlide || !s.layouts.some((l) => l.id === layout)) return false
    return this.changed('set_slide_layout', { slide: s.activeSlide, layout })
  }

  // ------------------------------------------------------------------------------ the offer (E10.5, D1533)
  /** The offer open on the slide shown (the strip under it), or `null`; none while a layout is being edited. */
  offer(): Offer | null {
    const s = this.state
    return s.editing ? null : offerOf(s.layouts, s.layoutOf[s.activeSlide])
  }

  /** Update layout · n slides instead: what was changed on the slide's provisional layout is made on the layout it
   *  came from, for every slide that follows that; the slide follows it again (one step). */
  updateLayoutInstead(): Promise<boolean> {
    if (!this.offer()) return Promise.resolve(false)
    return this.changed('update_layout_instead', { slide: this.state.activeSlide })
  }

  /** What Update layout · n slides instead would do, slide by slide (the preview, nothing changed); `null` when there
   *  is no offer or the server could not say. */
  async updateLayoutPreview(): Promise<Preview | null> {
    if (!this.offer()) return null
    const read = await this.attempt('update_layout_preview', { slide: this.state.activeSlide })
    return read === false ? null : (read as unknown as Preview)
  }

  /** New layout from this slide: the slide's provisional layout gets a name and says what it is for. A name another
   *  layout has is refused here, unasked (the dialog says why). */
  async nameLayout(name: string, purpose: string): Promise<boolean> {
    const offer = this.offer()
    const others = this.state.layouts.filter((l) => l.id !== offer?.provisional.id)
    if (!offer || nameRefused(name, others)) return false
    return this.changed('name_layout', { layout: offer.provisional.id, name: name.trim(), purpose: purpose.trim() })
  }

  /** Undo on the strip: the person's own steps are undone until the slide follows the layout it came from again (a
   *  later change on the same slide went into the provisional layout, Q35), at most as many as `limit`. */
  async takeOfferBack(limit = 20): Promise<boolean> {
    const s = this.state
    const slide = s.activeSlide
    const offer = this.offer()
    if (!offer) return false
    for (let i = 0; i < limit && s.layoutOf[slide] === offer.provisional.id; i++) {
      if (!(await this.undo())) return false
    }
    return s.layoutOf[slide] !== offer.provisional.id
  }

  /** Done: back to the slide the editor was opened from (or the first, if it went). */
  async leaveLayout(): Promise<void> {
    const s = this.state
    if (!s.editing) return
    const from = s.editing.from
    await this.slide.select(null)
    s.editing = null
    s.activeSlide = s.slides.some((x) => x.id === from) ? from : (s.slides[0]?.id ?? '')
    await this.lockObjects([])
  }

  /** While a layout is open, the others see me on it even with nothing selected (D1547). */
  protected override restingRegions(): Region[] {
    const editing = this.state.editing
    return editing ? [{ kind: 'objects', holder: editing.layout, ids: [] }] : []
  }

  /** How many others are on the layout being edited: their regions are on it (D1547). */
  othersOnLayout(): number {
    const s = this.state
    const layout = s.editing?.layout
    if (!layout) return 0
    return Object.entries(s.presence).filter(([who, p]) => who !== s.me.user && p.regions.some((r) => 'holder' in r && r.holder === layout)).length
  }

  /** The purposes the placeholders of the layout being edited have, but the one of `except`. */
  private purposesTaken(except = ''): string[] {
    const layout = this.state.editing?.layout
    return layout ? this.slideObjects(layout).filter((o) => o.id !== except).map(purposeOf).filter(Boolean) : []
  }

  /** Say what the layout being edited is for ("Compare two things"). */
  async describeLayout(purpose: string): Promise<boolean> {
    const layout = this.state.editing?.layout
    return !!layout && this.changed('describe_layout', { layout, purpose })
  }

  /** Add a placeholder of `kind` to the layout being edited, in `frame`; every slide that follows it gets an empty box
   *  there (D1544). A List is a text placeholder for now: there is no list style for its words yet. Its id, or null. */
  async addPlaceholder(kind: PlaceholderKind, frame: Frame): Promise<string | null> {
    const layout = this.state.editing?.layout
    if (!layout) return null
    const purpose = freePurpose(kind, this.purposesTaken())
    const done = await this.write('add_placeholder', { layout, kind: kind === 'picture' ? 'picture' : 'text', purpose, x: frame.x, y: frame.y, w: frame.w, h: frame.h })
    if (done === false) return null
    await this.select(done.object as string)
    return done.object as string
  }

  /** Make placeholder: a free text box or picture of the layout becomes a placeholder with a purpose of its own (its
   *  words the hint, a picture dropped, D1542, D1543); every slide that follows gets an empty box there. */
  async makePlaceholder(id: string): Promise<boolean> {
    const o = this.state.objects[id]
    if (!canBePlaceholder(o)) return false
    return this.changed('mark_placeholder', { id, purpose: freePurpose(o!.kind === 'image' ? 'picture' : 'text', this.purposesTaken(id)) })
  }

  /** Give a placeholder another purpose label; one another placeholder of the layout has is refused here, unasked (the
   *  panel says why in its field). */
  async setPurpose(id: string, purpose: string): Promise<boolean> {
    if (purposeRefused(purpose, this.purposesTaken(id))) return false
    return this.changed('mark_placeholder', { id, purpose: purpose.trim() })
  }

  /** Make a text placeholder a free object again: what slides hold there stays as free boxes, empty boxes go (D1544). */
  unmarkPlaceholder(id: string): Promise<boolean> {
    return this.changed('unmark_placeholder', { id })
  }

  /** Take in the layout a slide read names and what lies under the slide. `under` is back to front; `order` is front
   *  first (D1740). A layout already known is kept: the events keep it, and they know its placeholders too. */
  private takeUnder(slide: string, read: SlideRead): void {
    const s = this.state
    if (!read.layout) return
    s.layoutOf[slide] = read.layout
    if (s.order[read.layout]) return
    for (const o of read.under ?? []) s.objects[o.id] = o
    s.order[read.layout] = (read.under ?? []).map((o) => o.id).reverse()
  }

  /** The objects of a slide that colleagues have selected, and whether they hold them. */
  selectedByOthers(slide: string): Other[] {
    return othersOn(this.state, (holder) => holder === slide)
  }

  // ------------------------------------------------------------------------------ events
  /** A slide's tab shows how many objects it has; a selected object that went is let go of. */
  protected override objectsChanged(e: ObjectsEvent): void {
    const s = this.state
    const info = s.slides.find((x) => x.id === e.holder)
    if (info) info.objects = e.order.length
    this.track(this.slide.gone(e.removed))
  }

  protected onAppEvent(name: EventName, data: WireData): boolean {
    const s = this.state
    switch (name) {
      case 'slides':
        this.track(this.reload())
        return true
      case 'print_setup':
        s.printSetup = data.setup as PrintSetupData
        return true
      case 'labels':
        for (const [id, label] of Object.entries(data.labels as Record<string, Label | null>)) {
          if (label) s.labels[id] = label
          else delete s.labels[id]
        }
        return true
      case 'fields':
        s.referenced[data.paragraph as string] = data.fields as Shown[]
        return true
      case 'generated': {
        const { paragraph, entries } = data as { paragraph: string; entries: ContentsEntry[] | null }
        if (entries) s.agendas[paragraph] = entries
        else delete s.agendas[paragraph]
        return true
      }
      case 'lists':
        s.lists = data.lists as ListInfo[]
        return true
      case 'schemes':
        s.schemes = data.schemes as SchemeInfo[]
        return true
      case 'layouts':
        this.track(
          this.need()
            .request<LayoutInfo[]>('layouts')
            .then((layouts) => {
              s.layouts = layouts
              if (s.editing && !layouts.some((l) => l.id === s.editing!.layout)) void this.leaveLayout()
            }),
        )
        return true
      case 'slide_layout': {
        const { slide, layout } = data as { slide: string; layout: string }
        const was = s.layoutOf[slide]
        s.layoutOf[slide] = layout
        // the band counts the slides that follow a layout: one moved from the old to the new
        for (const l of s.layouts) l.slides += l.id === layout && was !== layout ? 1 : l.id === was && was !== layout ? -1 : 0
        // an older server has no `layout` read: what lies under the slide comes with its `slide` read
        const read = async () => (await this.loadLayout(layout)) || this.takeUnder(slide, await this.need().request<SlideRead>('slide', { slide }))
        if (!s.order[layout]) this.track(read())
        return true
      }
      case 'slide_notes':
        if (data.notes) s.notes[data.slide as string] = data.notes as string
        else delete s.notes[data.slide as string]
        return true
      case 'slide_time':
        if (typeof data.seconds === 'number') s.times[data.slide as string] = data.seconds
        else delete s.times[data.slide as string]
        return true
    }
    return false
  }

  // ------------------------------------------------------------------------------ doing things

  /** Put a container of `type` on the slide that is shown, in `frame`; its id, or null after telling why not. */
  async addContainer(type: string, frame: Frame): Promise<string | null> {
    const id = await this.addContainerAt(type, { slide: this.state.activeSlide, x: frame.x, y: frame.y }, { w: frame.w, h: frame.h }, undefined, true)
    if (id) await this.select(id)
    return id
  }

  /** The words of a text box are one fenced block (```latex … ```) of a type the server makes: the box becomes a container
   * of that type, in the same place and size, holding the text between the fences (D560). Its id, or null if the words
   * are not such a block (nothing is changed then) or the container could not be made (the box stays). */
  async fenceToContainer(id: string, words: string): Promise<string | null> {
    const box = this.state.objects[id]
    const fenced = parseFence(words, this.state.containerTypes.map((k) => k.type))
    if (!box || !fenced) return null
    const made = await this.addContainerAt(
      fenced.type,
      { slide: box.anchor.holder, x: box.anchor.x, y: box.anchor.y },
      { w: box.w, h: box.h },
      fenced.source,
    )
    if (!made) return null
    await this.removeObject(id)
    await this.select(made)
    return made
  }

  /** Put a text box on the slide that is shown, with `words` in it if any (one step); its id, or null after telling the
   * person why not. */
  addText(frame: Frame, words = ''): Promise<string | null> {
    return this.slide.insert(words ? { kind: 'text', text: words } : { kind: 'text' }, frame)
  }

  /** Put a shape from the library (or the document) on the slide that is shown. */
  addShape(shape: string, frame: Frame): Promise<string | null> {
    return this.slide.insert({ kind: 'shape', shape }, frame)
  }

  /**
   * Import a picture from disk and put it on the slide that is shown (E10.8); its id, or null after telling the
   * person why not. `data` is the file's bytes, base64 (see `lib/images.ts`'s `fileToBase64`); `sourcePath` is the
   * file's full path if the caller could get one — a plain web browser cannot, for its own security, and passes
   * `null`. Clipboard and drag-and-drop import are not built yet; this is the "browse a file" path only.
   */
  async addImage(picture: PictureImport, frame: Frame): Promise<string | null> {
    const id = await this.putPicture(picture, { slide: this.state.activeSlide, ...frame })
    if (id) await this.select(id)
    return id
  }

  /** Print the presentation another way (D917): layout and page, one step for everybody. */
  async setPrintSetup(setup: PrintSetupData): Promise<boolean> {
    return this.changed('set_print_setup', { setup })
  }

  // -- templates (E10.4, E10.22, D1539, D1540): Format ▸ Template, and File ▸ Save as template…
  /** Give the presentation the styles and colours of a template of the server (an id of `GET /api/templates`); its
   * layouts and slides stay. One step, one Undo. `changed` is false when it looked like that already; `false` after
   * saying why not. */
  async changeTheme(template: string): Promise<{ changed: boolean } | false> {
    return await this.changing('change_theme', template)
  }

  /** Give it the theme and the layouts of the template, matched by name (D1539). One step, one Undo. */
  async changeTemplate(template: string): Promise<{ changed: boolean } | false> {
    return await this.changing('change_template', template)
  }

  /** What `changeTemplate` would do, counted and not done (D1540); `false` after saying why not. */
  async templateChangePreview(template: string): Promise<ChangePreview | false> {
    return (await this.attempt('template_change_preview', { template })) as ChangePreview | false
  }

  /** A template file of this presentation, without its slides: it is recorded as an export (D1271). `false` after
   * saying why not (a note the server refuses, or the ai). */
  async saveAsTemplate(note: TemplateNote): Promise<TemplateFile | false> {
    return await this.recorded((await this.attempt('save_as_template', { ...note })) as TemplateFile | false)
  }

  /** One of the two changes, sent as any change is (D1432); whether it changed anything, or `false`. */
  private async changing(method: 'change_theme' | 'change_template', template: string): Promise<{ changed: boolean } | false> {
    const answer = await this.write(method, { template })
    return answer === false ? false : { changed: (answer as { changed: boolean }).changed }
  }

  // -- what a talk is prepared with: speaker notes and planned times (D342, D343)
  /** The speaker notes of a slide, Markdown; `""` if it has none. */
  notesOf(slide: string): string {
    return this.state.notes[slide] ?? ''
  }

  /** The planned time of a slide in whole seconds; `null` if it has none. */
  secondsOf(slide: string): number | null {
    return this.state.times[slide] ?? null
  }

  /** How long the talk is planned to take: the planned times added up, how many slides have one and how many do not
   * (D343: a slide without a time counts nothing, and the person is told so rather than given a guess). */
  plan(): { seconds: number; planned: number; unplanned: number } {
    const ids = this.state.slides.map((slide) => slide.id)
    const times = ids.map((id) => this.state.times[id]).filter((seconds): seconds is number => seconds !== undefined)
    return { seconds: times.reduce((a, b) => a + b, 0), planned: times.length, unplanned: ids.length - times.length }
  }

  // -- lists in text boxes (E9.21, E9.22). The server counts the items across every box of every slide, in reading order
  // (slide by slide, each front first, D1740); what is asked for here is structure, and the markers arrive as `labels`
  // events.
  /** The words of every object, in the order they are read, by object id: the order lists are counted in. */
  readingOrder(): string[] {
    return this.state.slides.flatMap((slide) =>
      stackOrder(this.state.order[slide.id], this.state.objects)
        .filter((o) => o.paragraph)
        .map((o) => o.id),
    )
  }

  /** The list item the words of the selected object are, or `null`. */
  selectedItem(): { list: string; level: number } | null {
    const id = this.state.selected
    return (id && this.state.objects[id]?.paragraph?.item) || null
  }

  /** The scheme of the list the selected object's words are an item of, or `null`. */
  selectedScheme(): string | null {
    const item = this.selectedItem()
    return (item && this.state.lists.find((l) => l.id === item.list)?.scheme) ?? null
  }

  /** Can the selected object's words be made an item: an object with words, and a document I may change? */
  canList(): boolean {
    const id = this.state.selected
    return !this.readOnly && !!id && !!this.state.objects[id]?.paragraph
  }

  /** May the list of the selected box go on from an earlier one: it is the list's first box, and a box of another
   *  list of the same scheme is read before it (the server's `continue_list` rule). */
  canContinue(): boolean {
    const item = this.selectedItem()
    const scheme = this.selectedScheme()
    if (!item || !scheme) return false
    const order = this.readingOrder()
    const itemOf = (id: string) => this.state.objects[id]?.paragraph?.item
    const first = order.findIndex((id) => itemOf(id)?.list === item.list)
    if (order[first] !== this.state.selected) return false
    return order.slice(0, first).some((id) => {
      const other = itemOf(id)
      return !!other && other.list !== item.list && this.state.lists.find((l) => l.id === other.list)?.scheme === scheme
    })
  }

  private async listRequest(...call: Call): Promise<boolean> {
    return this.changed(...call)
  }

  /** Bullets or numbers for the selected box, or (`null`) none; asking for what it is takes it out of its list. */
  makeList(scheme: string | null): Promise<boolean> {
    const id = this.state.selected
    return id && this.canList() ? this.listRequest('make_list', { paragraphs: [id], scheme }) : Promise.resolve(false)
  }

  /** Move the selected box's item one level in (`1`) or out (`-1`). */
  indent(by: 1 | -1): Promise<boolean> {
    const id = this.state.selected
    return id && this.selectedItem() ? this.listRequest('indent_item', { paragraphs: [id], by }) : Promise.resolve(false)
  }

  /** Let the list of the selected box go on where the nearest earlier list of its kind ends. */
  continueList(): Promise<boolean> {
    const id = this.state.selected
    return id && this.selectedItem() ? this.listRequest('continue_list', { paragraph: id }) : Promise.resolve(false)
  }

  /** Number the first level of the selected box's list from `start` on. */
  startAt(start: number): Promise<boolean> {
    const item = this.selectedItem()
    return item ? this.listRequest('list_start', { list: item.list, start }) : Promise.resolve(false)
  }

  /** What is drawn before the words of an object, and how far its level moves them in (em): its list marker, or the
   *  number its style gives it (a numbered slide title), which is not moved in. `null` for none. */
  markOf(id: string): { marker: string; indent: number } | null {
    const label = this.state.labels[id]
    if (!label) return null
    const item = this.state.objects[id]?.paragraph?.item
    const scheme = item && this.state.schemes.find((x) => x.id === this.state.lists.find((l) => l.id === item.list)?.scheme)
    return { marker: label.marker, indent: item ? item.level * (scheme?.indent ?? 1.6) : 0 }
  }

  // -- agendas (E9.31): a text box whose lines are the slide titles, derived by the server; its options are a table of
  // contents' (`BaseSession.setContents`), and it is taken away as any object is.
  /** The lines of an object that is an agenda, or `null` for any other object. */
  agendaOf(id: string): ContentsEntry[] | null {
    return this.state.objects[id]?.paragraph?.generated ? (this.state.agendas[id] ?? []) : null
  }

  /** Put an agenda on a slide (the one shown, by default) and select it. */
  async insertAgenda(slide: string = this.state.activeSlide): Promise<string | null> {
    if (!slide) return null
    const done = await this.write('insert_agenda', { slide })
    if (done === false) return null
    const id = done.object as string
    await this.select(id)
    return id
  }

  // -- references in the words of objects (step H) ------------------------------------------------------------------
  /** What a reference can point at, for the picker: the slide titles, numbered items and named things. */
  async referenceTargets(query = ''): Promise<ReferenceTarget[]> {
    try {
      return await this.need().request<ReferenceTarget[]>('reference_targets', { query })
    } catch {
      return [] // an older server knows no references
    }
  }

  /** Put a reference to `target` into the words of an object at `offset` (a UTF-16 offset of its words). */
  async insertReference(id: string, offset: number, target: string, show: Show): Promise<boolean> {
    const words = this.state.objects[id]?.paragraph?.text ?? ''
    const params = { paragraph: id, offset: pointOf(words, Math.min(offset, words.length)), target, show }
    return this.changed('insert_reference', params)
  }

  /** The first reference in the words of an object, as `{field, shown}`, or `null`. */
  referenceIn(id: string): { field: RefField; shown: Shown | undefined } | null {
    const field = this.state.objects[id]?.paragraph?.fields?.[0]
    return field?.kind === 'ref' ? { field, shown: this.state.referenced[id]?.[0] } : null
  }

  /** Write the notes of a slide (D342): one step in the history, for everybody. `""` clears them. */
  async setNotes(slide: string, notes: string): Promise<boolean> {
    return this.changed('set_slide_notes', { slide, notes })
  }

  /** Plan a time for a slide (D343), whole seconds; `null` takes the plan away. */
  async setTime(slide: string, seconds: number | null): Promise<boolean> {
    return this.changed('set_slide_time', { slide, seconds })
  }

  /** What the tab of slide `id` (the `index`th, from 0) says: its name, or its place while it has none. */
  slideLabel(id: string, index: number): string {
    return this.nameOf(id) || t('Slide {n}', { n: index + 1 })
  }

  async addSlide(): Promise<string | null> {
    const done = await this.write('add_slide')
    if (done === false) return null
    await this.showSlide(done.slide)
    return done.slide
  }

  /** Put a picture from disk into a slide's picture box (E10.27, a double click on the box): the box keeps the frame of
   *  its placeholder and the picture fills it, cut to fill. The box's id, or `null` after the person was told why not. */
  async fillPictureBox(box: string, picture: PictureImport): Promise<string | null> {
    const done = await this.write('put_picture', {
      id: box,
      data: picture.data,
      alt: picture.alt,
      source_name: picture.sourceName,
      source_path: picture.sourcePath,
      ...(picture.decorative ? { decorative: true } : {}),
    })
    return done === false ? null : box
  }

  /** Edit ▸ Delete Slide: take a slide away with everything on it, in one step that Undo takes back; the slide after it
   *  (else the one before) is shown then. The server keeps the last slide, and says so. */
  async removeSlide(slide: string = this.state.activeSlide): Promise<boolean> {
    const order = this.state.slides.map((s) => s.id)
    const at = order.indexOf(slide)
    if (at < 0) return false
    const next = order[at + 1] ?? order[at - 1]
    const shown = this.state.activeSlide === slide
    if (!(await this.changed('remove_slide', { slide }))) return false
    if (shown && next) await this.showSlide(next)
    return true
  }

  /** Edit ▸ Move Slide Left, Right, to Start, to End, and dragging a slide tab (E10.1, D2222): put a slide at another
   *  place, in one step that Undo takes back. `to` is a place (from 0) or a direction; a slide that is there already is
   *  not asked for, nor an unknown one. The slide shown stays shown. */
  async moveSlide(slide: string, to: number | 'left' | 'right' | 'start' | 'end'): Promise<boolean> {
    const order = this.state.slides.map((s) => s.id)
    const from = order.indexOf(slide)
    if (from < 0) return false
    const at = slidePlace(to, from, order.length)
    if (at === from || at < 0 || at >= order.length) return false
    return this.changed('move_slide', { slide, at })
  }

  move(id: string, x: number, y: number): Promise<boolean> {
    return this.fromLayout(id) ? this.seenChange('move_object', id, { x, y }) : this.slide.move(id, x, y)
  }

  moveMany(moves: readonly { id: string; x: number; y: number }[]): Promise<boolean> {
    return this.slide.moveMany(moves)
  }

  /** Align the objects at `edge` as one step (E10.37); refused whole if somebody else holds one (D2501). */
  alignMany(moves: readonly Move[], edge: Edge): Promise<boolean> {
    return this.slide.alignMany(moves, edge)
  }

  /** Space the objects out along `axis`, evenly (`gap` null) or `gap` apart, as one step (D2503). */
  distributeMany(moves: readonly Move[], axis: Axis, gap: number | null): Promise<boolean> {
    return this.slide.distributeMany(moves, axis, gap)
  }

  /** Make the objects the same width, height or size as one step (D2504). */
  sizeMany(sizes: readonly Resize[], measure: Measure): Promise<boolean> {
    return this.slide.sizeMany(sizes, measure)
  }

  /** Stack a row of objects edge to edge as one step, `row` holding every one of them (D2505). */
  stackMany(row: readonly Move[], axis: Axis): Promise<boolean> {
    return this.slide.stackMany(row, axis)
  }

  /** Dock the objects to the anchor as one step (D2506). */
  dockMany(moves: readonly Move[], axis: Axis): Promise<boolean> {
    return this.slide.dockMany(moves, axis)
  }

  /** Swap two objects as one step (D2508). */
  swapMany(moves: readonly Move[]): Promise<boolean> {
    return this.slide.swapMany(moves)
  }

  /** Fill the objects up to the anchor as one step (D2507). */
  fillMany(frames: readonly Reframe[], axis: Axis): Promise<boolean> {
    return this.slide.fillMany(frames, axis)
  }

  /** Stretch the objects to the anchor's far edge as one step (D2507). */
  stretchMany(frames: readonly Reframe[], axis: Axis): Promise<boolean> {
    return this.slide.stretchMany(frames, axis)
  }

  group(ids: readonly string[]): Promise<string | null> {
    return this.slide.group(ids)
  }

  ungroup(id: string): Promise<boolean> {
    return this.slide.ungroup(id)
  }

  paste(objects: readonly ClippedTree[]): Promise<string[] | null> {
    return this.slide.paste(objects)
  }

  resize(id: string, frame: Frame): Promise<boolean> {
    return this.fromLayout(id) ? this.seenChange('resize_object', id, { ...frame }) : this.slide.resize(id, frame)
  }

  override rotateObject(id: string, rotation: number): Promise<boolean> {
    return this.fromLayout(id) ? this.seenChange('rotate_object', id, { rotation }) : super.rotateObject(id, rotation)
  }

  /** Words written in a footer of the layout on the slide shown go to that slide only, and are offered once the person
   *  leaves the box, which is when they are written (E10.5). */
  override writeWords(id: string, text: string): Promise<boolean> {
    return this.fromLayout(id) ? this.seenChange('write_words', id, { text }) : super.writeWords(id, text)
  }

  override removeObject(id: string): Promise<boolean> {
    return this.fromLayout(id) ? this.seenChange('remove_object', id, {}) : super.removeObject(id)
  }

  /** Is this an object of the layout of the slide shown, seen on it (a logo, a footer, E10.5)? Changing it there is
   *  offered: the slide alone follows a layout of its own with the change. */
  fromLayout(id: string): boolean {
    const s = this.state
    const anchor = s.objects[id]?.anchor
    const layout = s.layoutOf[s.activeSlide]
    return anchor?.kind === 'slide' && !!layout && anchor.holder === layout && layout !== s.activeSlide
  }

  /** Change an object of the layout as seen on the slide shown; what is selected afterwards is its copy on the slide's
   *  own layout, which is the one drawn there now. */
  private async seenChange(method: MethodName, id: string, params: Record<string, unknown>): Promise<boolean> {
    const slide = this.state.activeSlide
    // the method's own parameters, with the object and the slide it is seen on (E3.2: the server checks them)
    if (!(await this.changed(...([method, { id, ...params, slide }] as Call)))) return false
    if (this.state.activeSlide !== slide || !this.state.selection.includes(id)) return true
    const copy = this.underOf(slide).find((o) => o.anchor.kind === 'slide' && o.anchor.copied_from === id)
    await this.select(copy?.id ?? null)
    return true
  }

  /** Hold an object to the grid (`snap` true) or release it (false); its own step in the history (E10.15). */
  async setSnap(id: string, snap: boolean): Promise<boolean> {
    return this.changed('set_snap', { id, snap })
  }

  // -- styles and the palette (E9.7, D200, D203). The same eight methods computes' session has, because the style
  // menu is one component talking to one `StyleHost` and neither knows which app it is in.
  /** Put a style into one slot of these targets — the one style API every app has (`apply_style`, D304). */
  async applyStyle(targets: StyleTarget[], style: string, slot: string): Promise<boolean> {
    return this.changed('apply_style', { targets, style, slot })
  }

  /** Change these targets only, in one slot: a new style from `parent`, named later (`deviate`, D75, D309). */
  async deviateStyle(parent: string, targets: StyleTarget[], slot: string, edit: CssEdit): Promise<boolean> {
    return this.changed('deviate', { parent, targets, slot, ...edit })
  }

  showSlide(slide: string): Promise<void> {
    return this.slide.show(slide)
  }

  /** Select an object (null: nothing). Selecting holds it; a colleague who holds it first keeps it. */
  select(id: string | null): Promise<void> {
    return this.slide.select(id)
  }

  selectMany(ids: readonly string[]): Promise<void> {
    return this.slide.selectMany(ids)
  }

  toggle(id: string): Promise<void> {
    // an object of the layout is changed on its own, never with others: one change, one offer (E10.5)
    if (this.fromLayout(id)) return this.select(id)
    const mixed = this.state.selection.some((x) => this.fromLayout(x))
    if (mixed) return this.select(id)
    return this.slide.toggle(id)
  }
}

/** The place a slide at `from` among `count` goes to: a place as it is, a direction worked out. */
function slidePlace(to: number | 'left' | 'right' | 'start' | 'end', from: number, count: number): number {
  if (typeof to === 'number') return to
  return { left: from - 1, right: from + 1, start: 0, end: count - 1 }[to]
}
