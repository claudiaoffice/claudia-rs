<script setup lang="ts">
import { oneObjectOnly } from '~/lib/fits/conditions'
import { usePointed } from '~/lib/pointed'
import { lookOnly } from '~/lib/replay'
import { viewTints } from '~/lib/replay-tint'
// The slide on screen: its objects, and what people do to them. A click selects (and holds) an object, dragging moves
// it, the handles resize it, a double click or Enter edits its text, Delete removes it, and a right click offers the
// same "Edit text"/"Delete" at the point clicked rather than letting the browser's own menu show through. A handle above
// the selection turns it (D1024); a turned object is drawn turned about the centre of its frame. Nothing is
// believed until the server says so: while the pointer is down the frame is a preview here, committed on pointer up.
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { pictureOf as clippedImport, useObjectClipboard } from '~/lib/object-clipboard'
import { CORNERS, GRID_SIZE, HANDLES, SLIDE_BOUNDS, SLIDE_H, SLIDE_W, besideRect, insertFrame, fitScale, moveFrame, nudgeOf, toSlide, turnCss, type Frame, type Handle } from '~/lib/geometry'
import { gridOf } from '~/lib/object-gestures'
import { useObjectInteraction } from '~/lib/object-interaction'
import { useObjectTurning } from '~/lib/object-turning'
import { cycleObject, objectName, spoken } from '~/lib/descriptions'
import { keysAreTheirs } from '~/lib/key-owner'
import { useNameAndDescribe } from '~/lib/use-name-and-describe'
import { childIn, drawnObjects, intoGroupPlane, outermost, pagePlace, turns } from '~/lib/groups'
import { listRows, placeSaid, reordered, rowsHere } from '~/lib/objects-list'
import type { ObjectsListRow } from '~/components/document/ObjectsList.vue'
import { boxAround, canTurn, liesWithin, moveTurned, outlineBox } from '~/lib/turning'
import { alignMoves, alignPreview, alignedAt, anchorOf, areaOf, barPlace, distributeMoves, dockMoves, gridAlignMoves, gridAlignPreview, heldAmong, movesPreview, reachFrames, reachPreview, referenceBox, sizePreview, sizeResizes, stackMoves, swapMoves, wholeRow, type AlignTo, type Arrangement, type Axis, type Edge, type Fitted, type Measure, type Move, type Placed, type Reframe, type Sized, type Step } from '~/lib/arrange'
import { imageDataUrl } from '~/lib/images'
import { cssOf as computedCss, fillsItsFrame, pointer, slideFrame, wordsCssOf, wordsOf, type ObjectBody, type SlideAnchor } from '~/lib/objects'
import { joinedMenus, type ContextMenuOf } from '~/lib/menus/assemble'
import { objectHandlers } from '~/lib/menus/object-handlers'
import { objectStyleHost } from '~/lib/object-style-host'
import { colorOf } from '~/lib/people'
import { thingKindLabel } from '~/lib/chat-references'
import { facetCss, scaleCss } from '~/lib/slide-style'
import { withDisplayInk } from '~/lib/style-css'
import type { SlideObject } from '~/lib/slide-session'
import { isOnSlide, type SlideHost } from '~/lib/slide-host'
import type { MenuItem } from '~/components/document/MenuBar.vue'
import { useI18n } from '~/lib/i18n'
import type { SlideMark } from '~/lib/slide-search-host'
import { containerView } from '~/lib/containers'
import { pictureHint, placeholderLabel, placeholderSaid, purposeOf } from '~/lib/layout-editor'

const { t } = useI18n()

// `showGrid` is the View menu's own preference (`lib/grid.ts`'s `useGrid`, held by SlideWorkspace.vue so the
// menu item and this canvas share the one choice) — whether the lines are drawn. It never gates snapping: an
// object snaps or not by its own `snap` field, grid lines shown or not (E10.15).
const props = defineProps<{
  session: SlideHost
  showGrid: boolean
  marks?: SlideMark[]
  /** The window's context menus, by the definition (D1644): an object's, and the slide's. */
  menuOf: ContextMenuOf
}>()
/** `styles` asks the workspace to open the all-styles dialog, which owns the modal layer. */
const emit = defineEmits<{ styles: []; agenda: [id: string]; 'move-to-sheet': [object: string]; 'change-chart': [object: string]; 'picture-box': [id: string] }>()
const session = props.session
const state = session.state
/** An object of the document as an object on a slide, or `undefined` (a workbook's objects hang at cells too). A member
 * of a group is given where it lies on the slide and at its angle there (D1746); `toSlide`'s helpers below turn a
 * change of it back into its group's plane. */
const slideObject = (id: string | null | undefined): SlideObject | undefined => {
  const o = id ? state.objects[id] : undefined
  if (isOnSlide(o)) return o
  if (o?.anchor.kind !== 'group') return undefined
  const at = pagePlace(state, o.id)
  return at ? ({ ...o, anchor: { kind: 'slide', holder: state.activeSlide, x: at.x, y: at.y }, rotation: at.rotation } as SlideObject) : undefined
}
/** Move an object to `(x, y)` of the slide: a member to where that is in its group's plane. */
function moveTo(id: string, x: number, y: number) {
  const o = slideObject(id)
  const inGroup = o && intoGroupPlane(state, id, { x, y, w: o.w, h: o.h }, o.rotation)
  return inGroup ? session.move(id, inGroup.x, inGroup.y) : session.move(id, x, y)
}
/** Give an object the frame `frame` on the slide: a member that frame in its group's plane. */
function resizeTo(id: string, frame: Frame) {
  const o = slideObject(id)
  const inGroup = o && intoGroupPlane(state, id, frame, o.rotation)
  return inGroup ? session.resize(id, { ...frame, x: inGroup.x, y: inGroup.y }) : session.resize(id, frame)
}
/** Turn an object to `rotation` degrees on the slide: a member to that angle less its groups' turn. */
function turnTo(id: string, rotation: number) {
  const o = slideObject(id)
  const inGroup = o && intoGroupPlane(state, id, slideFrame(o), rotation)
  return session.rotateObject(id, inGroup ? inGroup.rotation : rotation)
}

// ------------------------------------------------------------------------------ inside a group (D1746)
/** The groups gone inside, outermost first: Enter or a double press goes in, Esc comes out one level. */
const inside = ref<string[]>([])
const insideOf = computed(() => inside.value.at(-1) ?? null)
/** What a press on an object drawn on the slide takes: inside a group, the member of it the object is or lies in;
 * elsewhere the outermost group it lies in, or the object itself (D1749). A press outside the group leaves it. */
function pressTarget(id: string): string {
  const group = insideOf.value
  const child = group ? childIn(state.objects, group, id) : null
  if (child) return child
  inside.value = []
  return outerOf(id)
}
/** Go inside the selected group, with one of its members selected: the one `drawn` lies in, else its front one. */
async function goInside(group: string, drawn?: string) {
  const member = (drawn && childIn(state.objects, group, drawn)) || state.order[group]?.[0]
  if (!member) return
  inside.value = [...inside.value, group]
  await session.select(member)
}
/** Esc inside a group: the group is selected again, and the slide is shown whole if it was the outermost. */
async function comeOut() {
  const group = inside.value.at(-1)!
  inside.value = inside.value.slice(0, -1)
  await session.select(group)
}
// a group that went (ungrouped, removed, undone) is left
watch(
  () => inside.value.map((g) => state.objects[g]?.kind === 'group'),
  (there) => {
    const first = there.indexOf(false)
    if (first >= 0) inside.value = inside.value.slice(0, first)
  },
)
/** The way in, for the bar: the slide's name and the groups', "Opening ▸ Group 1". */
const way = computed(() => {
  const slide = session.nameOf(state.activeSlide) || t('Slide')
  return [slide, ...inside.value.map((g) => session.nameOf(g) || state.objects[g]?.name || t('Group'))].join(' ▸ ')
})
/** Is an object drawn on the slide outside the group gone into (it is veiled then)? */
const veiled = (id: string) => insideOf.value !== null && childIn(state.objects, insideOf.value, id) === null

/** Cut, Copy and Paste of a picture (D1229): one module for the three apps. A paste puts the picture where a new one goes,
 * at the size it had (and no further out than the slide). */
const clip = useObjectClipboard({
  selected: () => {
    const o = slideObject(state.selected) ?? null
    return o ? { id: o.id, body: o, asset: o.ref ? state.images[o.ref] : undefined } : null
  },
  readonly: () => session.readOnly,
  remove: (id) => session.removeObject(id),
  add: async (c) => {
    const w = Math.min(c.w, SLIDE_W)
    const h = Math.min(c.h, SLIDE_H)
    const at = insertFrame('image', c.w / c.h, session.slideObjects(state.activeSlide).length)
    await session.addImage(clippedImport(c), { x: Math.max(0, Math.min(at.x, SLIDE_W - w)), y: Math.max(0, Math.min(at.y, SLIDE_H - h)), w, h })
  },
  // any objects selected, a group with what it holds (D1751): a member copied alone is copied where it lies on the slide
  objects: () => {
    const trees = state.selection.map((id) => slideObject(id)).filter((o): o is SlideObject => !!o).map((o) => ({ object: o, members: membersOf(o.id) }))
    if (!trees.length) return null
    return { objects: trees, marker: trees.map(({ object }) => nameOf(object.id)).join(', ') }
  },
  removeObjects: () => session.removeObjects(state.selection),
  addObjects: (c) => session.paste(c.objects),
})
/** What a group holds, every level, each group before its members, front first: as a paste takes it. */
function membersOf(id: string): ObjectBody[] {
  // (a member this page does not know yet cannot be copied; the server would refuse it in the paste)
  return (state.order[id] ?? []).flatMap((member) => {
    const object = state.objects[member]
    return object ? [object, ...membersOf(member)] : []
  })
}
/** What a replay marks on this slide (D553): by object, what the step changed or what changed after it. */
const tints = computed(() => viewTints(state))
const replayClass = (id: string) => {
  const tint = tints.value.object(id)
  return tint && `replay-${tint}`
}

const MARGIN = 24
/** Screen pixels from the top edge of an object to the middle of its turn handle (the stem is 22, the hit area 32). */
const HANDLE_REACH = 38

const area = ref<HTMLElement | null>(null)
const slideEl = ref<HTMLElement | null>(null)
const editor = ref<{ focus(): void; take(): string; caretOffset(): number } | null>(null)
const size = ref({ w: 1200, h: 700 })
const scale = computed(() => fitScale(size.value, MARGIN))
const readonly = computed(() => lookOnly(state))
usePointed(state, area, (id) => `[data-id="${CSS.escape(id)}"]`)

/** What is drawn on the slide, back to front, a group as its members (D1746); a group being turned is drawn at the
 * angle being tried. */
const objects = computed(() => {
  const o = selected.value
  const trying = o?.kind === 'group' ? interaction.rotationOf(o.id) : null
  const tried = listPreview.value
  // what the layout of the slide shows beneath its own objects (D1546): drawn first, and selected and changed on the
  // slide like the rest, which is offered (E10.5). A workbook's slides have none.
  const under = session.underOf?.(state.activeSlide) ?? []
  if (trying === null && !tried) return [...under, ...session.slideObjects(state.activeSlide)]
  // a row of the Objects here list being dragged: the slide shows the order it would give (D1742)
  const order = tried ? { ...state.order, [tried.stack]: reordered(state.order[tried.stack] ?? [], tried.ids, heldIn(tried.ids)) } : state.order
  return [...under, ...drawnObjects<SlideAnchor>({ objects: state.objects, order }, state.activeSlide, trying === null ? {} : { [o!.id]: trying })]
})
/** What is drawn, front first as the page lists it, so that a screen reader reads the front one first (D1740, UX-116);
 * ``z`` paints each at its place, the back one lowest. */
const listed = computed(() => objects.value.map((o, back) => ({ o, z: back + 1 })).reverse())
/** The objects of the slide itself, a group as one: what Select all and a drawn frame take. */
const onSlide = computed(() => (state.order[state.activeSlide] ?? []).map((id) => slideObject(id)).filter((o): o is SlideObject => !!o))
/** The outermost group an object drawn on the slide belongs to, or the object itself: what a press on it takes. */
const outerOf = (id: string) => outermost(state.objects, id)
/** Does this object turn? A group only when everything in it does (D1748). */
const turnsNow = (o: SlideObject) => (o.kind === 'group' ? turns(state, o.id) : canTurn(o.kind))
/** What a search found in the words of an object (E10.19), to draw there. */
const marksOf = (id: string) => (props.marks ?? []).filter((m) => m.object === id)
const others = computed(() => session.selectedByOthers(state.activeSlide))

// ------------------------------------------------------------------------------ the screen scale
let watcher: ResizeObserver | null = null
onMounted(() => {
  if (!area.value) return
  const measure = () => (size.value = { w: area.value!.clientWidth, h: area.value!.clientHeight })
  measure()
  watcher = new ResizeObserver(measure)
  watcher.observe(area.value)
})
onBeforeUnmount(() => watcher?.disconnect())

// ------------------------------------------------------------------------------ how objects look
const px = (units: number) => `${Math.round(units * scale.value * 100) / 100}px`

/** The grid lines, drawn with a CSS background rather than one element per line; absent entirely when hidden,
 * so the slide prints and exports (D123, once that exists) exactly as it is without it. */
const gridStyle = computed(() => (props.showGrid ? { backgroundSize: `${px(GRID_SIZE)} ${px(GRID_SIZE)}` } : {}))

/** Where an object is on the screen; a frame being dragged replaces the one the server knows, and an object of a
 * selection being dragged as one is drawn where the drag has taken it. */
function frameOf(o: SlideObject): Frame {
  const own = interaction.frameOf(o.id)
  if (own) return own
  const f = slideFrame(o)
  const g = interaction.gesture.value
  if (!g || g.grab !== 'move' || !g.moved) return f
  const outer = outerOf(o.id)
  const carried = g.subject.id === SELECTION ? state.selection.includes(outer) : g.subject.id === outer && outer !== o.id
  return carried ? { ...f, x: f.x + g.frame.x - g.subject.frame.x, y: f.y + g.frame.y - g.subject.frame.y } : f
}
/** How far an object is turned on the screen: the turn being tried while the handle or Rotate By… is at work, else its own. */
function rotationOf(o: SlideObject): number {
  return interaction.rotationOf(o.id) ?? o.rotation
}
function boxStyle(o: SlideObject) {
  const f = frameOf(o)
  return { left: px(f.x), top: px(f.y), width: px(f.w), height: px(f.h), ...turnCss(rotationOf(o)) }
}
function cssOf(o: SlideObject) {
  // withDisplayInk: a text object's default ink, genuinely black in the document (D28/2026-11-06), still needs to
  // read against a dark slide canvas in dark mode — display-only, same fix as composes' paragraphCss.
  return withDisplayInk(scaleCss(computedCss(state.styles, o), scale.value))
}
/** The look of an object's words: its paragraph's style, not the object's own (D304, D310). */
function wordsCss(o: SlideObject) {
  return withDisplayInk(scaleCss(wordsCssOf(state.styles, o), scale.value))
}
function outline(o: SlideObject) {
  const shape = pointer(o, 'shape')
  return shape ? (state.shapes[shape] ?? null) : null
}
function textBox(o: SlideObject) {
  const area = outline(o)?.text_area ?? { x: 0, y: 0, w: 100, h: 100 }
  const pad = o.kind === 'text' ? 0 : 8 // a shape's text is not written right up to its edge
  const f = frameOf(o)
  return {
    left: `calc(${(area.x / 100) * f.w * scale.value}px + ${pad * scale.value}px)`,
    top: `calc(${(area.y / 100) * f.h * scale.value}px + ${pad * scale.value}px)`,
    width: `calc(${(area.w / 100) * f.w * scale.value}px - ${2 * pad * scale.value}px)`,
    height: `calc(${(area.h / 100) * f.h * scale.value}px - ${2 * pad * scale.value}px)`,
  }
}
/** Each slot draws only the facets it reads (D304), by the server's own table (`style_model`): the words their
 * text and paragraph, a text box's box its box, a shape's outline its paint. */
const facets = computed(() => state.styleModel?.facets)
function words(o: SlideObject): Record<string, string> {
  return facetCss(wordsCss(o), facets.value, ['text', 'paragraph'])
}
/** A text box's box — background, padding, a border per side (D310); a shape's box is its outline instead. */
function frameCss(o: SlideObject): Record<string, string> {
  return o.kind === 'text' ? { ...facetCss(cssOf(o), facets.value, ['box']), 'box-sizing': 'border-box' } : {}
}
function paintCss(o: SlideObject): Record<string, string> {
  return facetCss(cssOf(o), facets.value, ['outline'])
}
function textStyle(o: SlideObject): Record<string, string> {
  const centered = o.kind === 'shape'
  return { ...words(o), ...frameCss(o), display: 'flex', 'flex-direction': 'column', 'justify-content': centered ? 'center' : 'flex-start', ...textBox(o) }
}
function editorStyle(o: SlideObject): Record<string, string> {
  return { ...words(o), ...frameCss(o), ...textBox(o) }
}
function pictureOf(o: SlideObject) {
  const image = pointer(o, 'image')
  return image ? (state.images[image] ?? null) : null
}
/** The `<img>` source for an image object's picture, or '' before the asset has loaded (`images`/`objects`'s own
 * event may arrive in either order on first load). */
function pictureSrc(o: SlideObject): string {
  const asset = pictureOf(o)
  return asset ? imageDataUrl(asset) : ''
}
/** What a container shows: its picture or why there is none yet (D560). */
const faceOf = (o: SlideObject) => containerView(state, o, imageDataUrl)
/** The container whose text is being written, if any: it has an editor of its own (`ContainerEditor.vue`). */
const containerEditing = ref<string | null>(null)
async function commitContainer(o: SlideObject, text: string) {
  containerEditing.value = null
  area.value?.focus({ preventScroll: true })
  const definition = pointer(o, 'container')
  if (definition) await session.setContainerSource(definition, text)
}
function cancelContainer() {
  containerEditing.value = null
  area.value?.focus({ preventScroll: true })
}
/** What a screen reader reads an object by: its own name, its description as its description (UX-126); one with no
 * name yet says its kind and its description (or its words), or that it is decoration. A placeholder says its purpose. */
const read = (o: SlideObject) => {
  if (purposeOf(o)) return { name: placeholderSaid(o), description: '' }
  const said = objectName(o, { shape: outline(o)?.name, words: wordsOf(o) })
  const heard = spoken(o, session.nameOf(o.id) ?? o.name, said)
  // a named shape still says what it looks like after its name ("Shape 1, Triangle"), as its kind did before
  const look = o.kind === 'shape' ? outline(o)?.name : undefined
  return heard.name !== said && look ? { ...heard, name: `${heard.name}, ${look}` } : heard
}
const label = (o: SlideObject) => read(o).name
/** What an empty text box says while I edit: its placeholder's words, the hint the layout gives it (D1542), else how
 * to fill it. Never drawn in the show, print or an export. */
const emptyHint = (o: SlideObject) => session.placeholderOf?.(o.id)?.paragraph?.text || t('Double-click to type')

// ------------------------------------------------------------------------------ selection, dragging, resizing
/** What a press and a drag do is `lib/object-interaction.ts`'s, the same in all three apps (D1221); this is what
 * creates tells it about its slide. */
const interaction = useObjectInteraction({
  get bounds() {
    return SLIDE_BOUNDS
  },
  get scale() {
    return scale.value
  },
  get readonly() {
    return readonly.value
  },
  tellLookOnly: () => session.tellLookOnly(), // a viewer's drag (UX-69)
  toUnits: (event) => point(event),
  subject(id) {
    if (id === SELECTION) {
      const box = selectionBox()
      return box ? { id, frame: box, rotation: 0, aspect: null, grid: null } : null
    }
    const o = slideObject(id)
    return o ? { id, frame: slideFrame(o), rotation: o.rotation, aspect: aspectOf(o), grid: gridOf(o.snap) } : null
  },
  async commit(change) {
    if (change.kind === 'move' && change.id === SELECTION) {
      const box = selectionBox()
      return box ? moveSelectionBy(change.x - box.x, change.y - box.y) : false
    }
    if (change.kind === 'move') return moveTo(change.id, change.x, change.y)
    if (change.kind === 'resize') return resizeTo(change.id, change.frame)
    return turnTo(change.id, change.rotation)
  },
})
/** A turn being tried from Rotate By… (open to Done): a ref, so the template unwraps it. */
const { rotatePreview } = interaction

const selected = computed(() => (slideObject(state.selected) ?? null))

// ------------------------------------------------------------------------------ several objects at once (D1745)
/** The id a drag of the whole selection goes by: no object's id can start with an asterisk. */
const SELECTION = '*selection'
/** The objects selected on the slide shown. */
const chosen = computed(() => state.selection.map((id) => slideObject(id)).filter((o): o is SlideObject => !!o))
/** The objects selected when there are several (one selected object is `selected`). */
const several = computed(() => (chosen.value.length > 1 ? chosen.value : []))
/** The box around the outlines of the selection, which a drag keeps on the slide; `null` with nothing selected. */
function selectionBox(): Frame | null {
  return chosen.value.length ? boxAround(chosen.value.map((o) => outlineBox(slideFrame(o), o.rotation))) : null
}
/** Move every selected object by the same amount: one step in the history. */
function moveSelectionBy(dx: number, dy: number): Promise<boolean> {
  if (dx === 0 && dy === 0) return Promise.resolve(true)
  return session.moveMany(chosen.value.map((o) => ({ id: o.id, x: o.anchor.x + dx, y: o.anchor.y + dy })))
}
/** Select these objects, leaving out what a colleague holds; the person is told what was left out and who holds it. */
function selectFree(ids: string[]): Promise<void> {
  const held = new Map(others.value.filter((x) => x.locked).map((x) => [x.id, x.user]))
  const left = ids.filter((id) => held.has(id))
  if (left.length) {
    const said = left.map((id) => t('{name} is held by {user} and is not selected.', { name: nameOf(id), user: held.get(id)! }))
    session.notice(said.join(' '), 'info')
  }
  return session.selectMany(ids.filter((id) => !held.has(id)))
}

// ------------------------------------------------------------------------------ the arrange bar (E10.37)
/** What the objects line up with, chosen in the bar; it stays while the window is open. */
const alignTo = ref<AlignTo>('anchor')
/** The object the pin was moved to; while it is selected it is the anchor, else the object picked last (D2502). */
const pinned = ref<string | null>(null)
/** What the last alignment came to, for a screen reader. */
const alignSaid = ref('')
const anchorId = computed(() => anchorOf(state.selection, pinned.value))
/** The bar shows over a selection of several, in creates, to a person who may change the slide. */
const arranging = computed(
  () => !!session.alignMany && !!session.distributeMany && !!session.sizeMany && !!session.stackMany && !!session.dockMany && !!session.swapMany && !!session.fillMany && !!session.stretchMany && several.value.length > 1 && !readonly.value && !editing.value,
)
const arrangeAt = computed(() => (arranging.value ? selectionBox() : null))
/** Whether distributing keeps a fixed gap, and the gap in slide units (D2503); else it spaces evenly. */
const gapFixed = ref(false)
const gapSize = ref(20)
const arrangeBar = ref<{ $el: HTMLElement } | null>(null)
/** The bar's size on screen, measured once it is drawn, so that it can be kept on the slide. */
const barSize = ref({ w: 0, h: 0 })
watch(
  // measured again when the gap field comes or goes, which makes the bar wider or narrower, and when the slide's scale
  // changes, which may wrap it onto more lines
  () => [arrangeBar.value?.$el, gapFixed.value, scale.value] as const,
  async ([el]) => {
    await nextTick()
    if (el) barSize.value = { w: el.offsetWidth, h: el.offsetHeight }
  },
)
/** Room above the selection for the bar: the anchor's pin lies there too. */
const BAR_GAP = 30
const arrangeStyle = computed(() => {
  const box = arrangeAt.value
  if (!box) return {}
  const s = scale.value
  const at = barPlace({ x: box.x * s, y: box.y * s, w: box.w * s, h: box.h * s }, { w: SLIDE_W * s, h: SLIDE_H * s }, barSize.value, BAR_GAP)
  return { left: `${at.left}px`, top: `${at.top}px`, maxWidth: `${SLIDE_W * s}px` }
})
const EDGE_SAID: Record<Edge, () => string> = {
  left: () => t('left'),
  centre: () => t('centre'),
  right: () => t('right'),
  top: () => t('top'),
  middle: () => t('middle'),
  bottom: () => t('bottom'),
}
/** The selection as sizing sees it: each object's own frame, its turn and the proportions it keeps (D2504). */
function sizedObjects(): Sized[] {
  return chosen.value.map((o) => ({ id: o.id, frame: slideFrame(o), rotation: o.rotation, aspect: aspectOf(o) }))
}
/** The selection as fill and stretch see it: sized, and the place each one's anchor holds (D2507). */
function fittedObjects(): Fitted[] {
  return chosen.value.map((o) => ({ id: o.id, frame: slideFrame(o), rotation: o.rotation, aspect: aspectOf(o), at: { x: o.anchor.x, y: o.anchor.y } }))
}
function placedObjects(): Placed[] {
  return chosen.value.map((o) => ({ id: o.id, box: outlineBox(slideFrame(o), o.rotation), at: { x: o.anchor.x, y: o.anchor.y } }))
}
const SLIDE_BOX: Frame = { x: 0, y: 0, w: SLIDE_W, h: SLIDE_H }
/** The content area of the slide shown (D2509): the box around its layout's placeholders; `null` without any. */
const contentBox = computed(() => session.contentAreaOf?.(state.activeSlide) ?? null)
/** The area the commands go by: the content area relative to it, else the slide. */
const areaNow = () => areaOf(alignTo.value, SLIDE_BOX, contentBox.value)
/** The content area, outlined while the objects line up with it, so that it is plain where it lies. */
const contentShown = computed(() => (arranging.value && alignTo.value === 'content' ? contentBox.value : null))
/** What the selection lines up with: the anchor's box, the box around it, the slide or the content area. */
function referenceOf(placed: Placed[]): Frame {
  return referenceBox(alignTo.value, placed, anchorId.value, areaNow())
}

/** The moves of stacking or docking along `axis` (D2505, D2506). */
function shiftMovesOf(placed: Placed[], step: 'stack' | 'dock', axis: Axis): Move[] {
  if (step === 'dock') return dockMoves(placed, axis, anchorId.value)
  return stackMoves(placed, axis, alignTo.value, anchorId.value, areaNow())
}

function distributeMovesOf(placed: Placed[], axis: Axis): Move[] {
  return distributeMoves(placed, axis, gapFixed.value ? gapSize.value : null, alignTo.value, anchorId.value, areaNow())
}

/** The button of the bar pointed at or focused; its result shows as ghosts until it is left. */
const previewed = ref<Arrangement | null>(null)
const arrangePreview = computed(() => {
  const what = previewed.value
  if (!arranging.value || !what) return null
  const placed = placedObjects()
  if ('edge' in what) {
    if (alignTo.value === 'grid') return gridAlignPreview(placed, what.edge, GRID_SIZE, SLIDE_BOX)
    return alignPreview(placed, what.edge, referenceOf(placed))
  }
  if ('measure' in what) {
    const sized = sizedObjects()
    return sizePreview(sized, sizeResizes(sized, what.measure, alignTo.value, anchorId.value))
  }
  if ('swap' in what) return movesPreview(placed, swapMoves(placed))
  if ('step' in what) {
    if (what.step === 'stack' || what.step === 'dock') return movesPreview(placed, shiftMovesOf(placed, what.step, what.axis))
    const fitted = fittedObjects()
    return reachPreview(fitted, reachFrames(fitted, what.step, what.axis, anchorId.value))
  }
  return movesPreview(placed, distributeMovesOf(placed, what.axis))
})
/** The pins show while the objects line up with the anchor, and while a step that always takes the anchor is
 *  previewed (D2506, D2507), so that it is plain which object that is. */
const showPins = computed(() => {
  const what = previewed.value
  return alignTo.value === 'anchor' || (!!what && 'step' in what && what.step !== 'stack')
})
watch(arrangeAt, (box) => {
  if (!box) previewed.value = null
})

/** Line the selection up at `edge`: one step, or nothing at all if a colleague holds one of the objects (D2501). */
/** Whether a colleague holds one of the selected objects: then nothing is arranged, and the person is told which
 *  object and who holds it (D2501). The server refuses a step that moves a held object too; this also covers one that
 *  would stay where it is, such as the anchor. */
function refusedAsHeld(): boolean {
  const held = new Map(others.value.filter((x) => x.locked).map((x) => [x.id, x.user]))
  const taken = heldAmong(state.selection, held)
  if (!taken.length) return false
  alignSaid.value = ''
  session.notice(taken.map((x) => t('{name} is held by {user}, so nothing was arranged.', { name: nameOf(x.id), user: x.user })).join(' '), 'warning')
  return true
}

async function alignSelection(edge: Edge) {
  if (refusedAsHeld()) return
  const placed = placedObjects()
  if (alignTo.value === 'grid') return alignToGrid(placed, edge)
  const reference = referenceOf(placed)
  const moves = alignMoves(placed, edge, reference)
  const vars = { count: placed.length, edge: EDGE_SAID[edge](), at: alignedAt(edge, reference) }
  if (!moves.length) {
    alignSaid.value = t('{count} objects are aligned at {edge} {at} already', vars)
    return
  }
  alignSaid.value = (await session.alignMany!(moves, edge)) ? t('{count} objects aligned at {edge} {at}', vars) : ''
}

/** Line each object up at `edge` with the grid line nearest to it (D2510): one step, as `alignSelection`. */
async function alignToGrid(placed: Placed[], edge: Edge) {
  const moves = gridAlignMoves(placed, edge, GRID_SIZE, SLIDE_BOX)
  const vars = { count: placed.length, edge: EDGE_SAID[edge]() }
  if (!moves.length) {
    alignSaid.value = t('{count} objects are aligned at {edge} on the grid already', vars)
    return
  }
  alignSaid.value = (await session.alignMany!(moves, edge)) ? t('{count} objects aligned at {edge} on the grid', vars) : ''
}

/** What making the selection alike came to, for a screen reader: a sentence for each measure, as languages put the
 *  measure in different places. */
const SIZED_SAID: Record<Measure, { done: (count: number) => string; already: (count: number) => string }> = {
  width: {
    done: (count) => t('{count} objects made the same width', { count }),
    already: (count) => t('{count} objects have the same width already', { count }),
  },
  height: {
    done: (count) => t('{count} objects made the same height', { count }),
    already: (count) => t('{count} objects have the same height already', { count }),
  },
  size: {
    done: (count) => t('{count} objects made the same size', { count }),
    already: (count) => t('{count} objects have the same size already', { count }),
  },
}
/** Make the selection the same width, height or size (D2504): one step, or nothing if a colleague holds one (D2501). */
async function sizeSelection(measure: Measure) {
  if (refusedAsHeld()) return
  const sized = sizedObjects()
  const resizes = sizeResizes(sized, measure, alignTo.value, anchorId.value)
  const said = SIZED_SAID[measure]
  if (!resizes.length) {
    alignSaid.value = said.already(sized.length)
    return
  }
  alignSaid.value = (await session.sizeMany!(resizes, measure)) ? said.done(sized.length) : ''
}

const AXIS_SAID: Record<Axis, () => string> = {
  across: () => t('horizontally'),
  down: () => t('vertically'),
}
/** Space the selection out along `axis` (D2503): one step, or nothing at all if a colleague holds one (D2501). */
async function distributeSelection(axis: Axis) {
  if (refusedAsHeld()) return
  const placed = placedObjects()
  const moves = distributeMovesOf(placed, axis)
  const gap = gapFixed.value ? gapSize.value : null
  const vars = { count: placed.length, axis: AXIS_SAID[axis](), spacing: gap === null ? t('evenly') : t('{gap} apart', { gap }) }
  if (!moves.length) {
    alignSaid.value = t('{count} objects are distributed {axis}, {spacing} already', vars)
    return
  }
  alignSaid.value = (await session.distributeMany!(moves, axis, gap)) ? t('{count} objects distributed {axis}, {spacing}', vars) : ''
}
/** What a step came to, for a screen reader: a sentence for each step, as languages put the direction in different
 *  places. */
const STEP_SAID: Record<Step, { done: (vars: Record<string, string | number>) => string; already: (vars: Record<string, string | number>) => string }> = {
  stack: {
    done: (vars) => t('{count} objects stacked {axis}', vars),
    already: (vars) => t('{count} objects are stacked {axis} already', vars),
  },
  dock: {
    done: (vars) => t('{count} objects docked {axis} to the anchor', vars),
    already: (vars) => t('{count} objects are docked {axis} to the anchor already', vars),
  },
  fill: {
    done: (vars) => t('{count} objects filled {axis} up to the anchor', vars),
    already: (vars) => t('Nothing to fill {axis}: the objects reach the anchor already or are turned', vars),
  },
  stretch: {
    done: (vars) => t('{count} objects stretched {axis} to the anchor\'s far edge', vars),
    already: (vars) => t('Nothing to stretch {axis}: the objects reach the anchor\'s far edge already or are turned', vars),
  },
}
const STEP_AXIS: Record<Axis, () => string> = {
  across: () => t('across'),
  down: () => t('down'),
}
/** Stack, dock, fill or stretch the selection along `axis` (D2505–D2507): one step, or nothing if a colleague holds
 *  one of the objects (D2501). */
async function stepSelection(step: Step, axis: Axis) {
  if (refusedAsHeld()) return
  const vars = { count: chosen.value.length, axis: STEP_AXIS[axis]() }
  const said = STEP_SAID[step]
  const placed = placedObjects()
  const moves = step === 'stack' || step === 'dock' ? shiftMovesOf(placed, step, axis) : []
  const frames = step === 'fill' || step === 'stretch' ? reachFrames(fittedObjects(), step, axis, anchorId.value) : []
  if (!moves.length && !frames.length) {
    alignSaid.value = said.already(vars)
    return
  }
  alignSaid.value = (await sendStep(step, placed, moves, frames, axis)) ? said.done(vars) : ''
}
/** Send a step as its own request: a stack as its whole row (D2505), so that it is named for every object in it. */
function sendStep(step: Step, placed: Placed[], moves: Move[], frames: Reframe[], axis: Axis): Promise<boolean> {
  switch (step) {
    case 'stack':
      return session.stackMany!(wholeRow(placed, moves), axis)
    case 'dock':
      return session.dockMany!(moves, axis)
    case 'fill':
      return session.fillMany!(frames, axis)
    case 'stretch':
      return session.stretchMany!(frames, axis)
  }
}
/** Swap two objects (D2508); with more or fewer selected it only says that it needs two. */
async function swapSelection() {
  const moves = swapMoves(placedObjects())
  if (!moves.length) {
    alignSaid.value = t('Swap needs exactly two objects')
    return
  }
  if (refusedAsHeld()) return
  alignSaid.value = (await session.swapMany!(moves)) ? t('2 objects swapped') : ''
}
watch(
  () => state.selection.length,
  (count) => {
    if (count === 0) pinned.value = null
  },
)
function nameOf(id: string): string {
  const o = slideObject(id)
  return o ? o.name || label(o) : id
}
/** Edit ▸ Select Next / Previous Object and Tab (D1740, D1743): the next object of the stack I am in (the slide, or the
 * group gone inside), front first, toward the back; with nothing selected the front one (previous: the back one).
 * Wraps round; `wrap` false gives `false` at the end instead, so that Tab can leave the slide (BITV 2.1.2). */
function stepObject(step: 1 | -1, wrap = true): boolean {
  const ids = [...(state.order[insideOf.value ?? state.activeSlide] ?? [])]
  const now = selected.value?.id ?? null
  const at = now === null ? -1 : ids.indexOf(now)
  if (!wrap && ((step > 0 && at === ids.length - 1) || (step < 0 && at === 0))) return false
  const id = cycleObject(ids, at < 0 ? null : now, step)
  if (id === null) return false
  void session.select(id)
  area.value?.focus({ preventScroll: true })
  return true
}
/** Edit ▸ Select All Objects (Ctrl+A): every object of the slide; while words are written, all the words instead. */
async function selectAll() {
  if (editing.value) return void document.execCommand('selectAll')
  await selectFree(onSlide.value.map((o) => o.id))
}
/** A frame drawn on the empty slide, from where the press was to where the pointer is, in slide units. */
const drawing = ref<{ from: { x: number; y: number }; to: { x: number; y: number } } | null>(null)
const drawn = computed<Frame | null>(() => {
  const d = drawing.value
  if (!d) return null
  return { x: Math.min(d.from.x, d.to.x), y: Math.min(d.from.y, d.to.y), w: Math.abs(d.to.x - d.from.x), h: Math.abs(d.to.y - d.from.y) }
})
/** The frame is let go: what lies wholly inside it is selected; a press that did not travel selects nothing. */
async function finishDrawing() {
  const frame = drawn.value
  drawing.value = null
  if (!frame || (frame.w * scale.value < DRAW_THRESHOLD && frame.h * scale.value < DRAW_THRESHOLD)) return session.select(null)
  await selectFree(onSlide.value.filter((o) => liesWithin(outlineBox(slideFrame(o), o.rotation), frame)).map((o) => o.id))
}
/** Screen pixels a press on the empty slide travels before it draws a frame. */
const DRAW_THRESHOLD = 4
const selectedFrame = computed(() => (selected.value ? frameOf(selected.value) : null))
/** An image always keeps its own proportions, the same way a shape with a fixed `aspect` does (the server
 * refuses a `resize_object` that would not keep it, `claudia_creates._check_visual`). */
function aspectOf(o: SlideObject): number | null {
  if (o.kind === 'group') return keepsAspect(o.id) ? o.w / o.h : null // scaled as a whole, so its members keep theirs
  if (o.kind === 'image') {
    const asset = pictureOf(o)
    return asset ? asset.width / asset.height : null
  }
  return outline(o)?.aspect ?? null
}
/** Does a group hold, at any depth, an object that keeps its proportions (a picture, a circle)? */
function keepsAspect(group: string): boolean {
  return (state.order[group] ?? []).some((id) => {
    const o = slideObject(id)
    return !!o && (o.kind === 'group' ? keepsAspect(id) : aspectOf(o) !== null)
  })
}
/** The turn handle is for an object that turns (not a chart), when it can be changed and is not being written in. */
function handleTurns(id: string): boolean {
  const o = slideObject(id)
  return !!o && turnsNow(o) && !readonly.value && !editing.value && !containerEditing.value
}
const turnable = computed(() => !!selected.value && handleTurns(selected.value.id))
const selectedTurn = computed(() => (selected.value ? rotationOf(selected.value) : 0))
/** Where the name chip sits: the top-left corner of the selected object's outline (D1752). */
const nameChipAt = computed(() => (selectedFrame.value ? outlineBox(selectedFrame.value, selectedTurn.value) : null))
/** A name field left empty: the name stays, and the page says so. */
function nameKept(id: string) {
  session.notice(t('A name cannot be empty: {name} keeps its name.', { name: nameOf(id) }), 'warning')
}
/** Where the handle would be is off the slide (an object at the top edge, say): it goes to the other side of the object
 * instead, so it can always be reached. The stem and the chip go with it. */
const handleBelow = computed(() => {
  const f = selectedFrame.value
  if (!f) return false
  const radians = (selectedTurn.value * Math.PI) / 180
  const reach = (f.h * scale.value) / 2 + HANDLE_REACH
  const x = (f.x + f.w / 2) * scale.value + reach * Math.sin(radians)
  const y = (f.y + f.h / 2) * scale.value - reach * Math.cos(radians)
  const edge = 16
  return x < edge || y < edge || x > SLIDE_W * scale.value - edge || y > SLIDE_H * scale.value - edge
})
const handles = computed<Handle[]>(() => {
  const o = selected.value
  if (!o || readonly.value || editing.value || containerEditing.value) return []
  return aspectOf(o) !== null ? CORNERS : HANDLES
})

function point(event: { clientX: number; clientY: number }) {
  const box = slideEl.value!.getBoundingClientRect()
  return toSlide(event.clientX, event.clientY, box, scale.value)
}

/** The object last pressed, as drawn: what Enter on its group goes inside to. */
let lastPressed: string | undefined
/** A double press: on a member of a group, go inside to it (one level at a time); on an object, write in it. */
function onDouble(drawn: SlideObject) {
  const target = pressTarget(drawn.id)
  if (target === drawn.id) return void beginEdit(drawn.id)
  if (state.objects[target]?.kind === 'group') void goInside(target, drawn.id)
}
async function onObjectDown(event: PointerEvent, drawn: SlideObject) {
  if (event.button !== 0) return
  event.stopPropagation()
  lastPressed = drawn.id
  const o = slideObject(pressTarget(drawn.id)) ?? drawn // a press on a member takes its group (D1749)
  if (editing.value && editing.value.id === o.id) return
  const target = event.currentTarget as HTMLElement
  target.setPointerCapture(event.pointerId)
  await commitEdit()
  area.value?.focus({ preventScroll: true })
  if (event.shiftKey) return void session.toggle(o.id) // Shift and a press: one more, or one less (D1745)
  if (state.selection.length > 1 && state.selection.includes(o.id)) {
    pressedInSelection = o.id // a press that does not move selects this one alone, at the release
    return void interaction.begin(SELECTION, 'move', event)
  }
  interaction.begin(o.id, 'move', event)
  session.select(o.id)
}

function onHandleDown(event: PointerEvent, handle: Handle) {
  const o = selected.value
  if (!o || event.button !== 0) return
  event.stopPropagation()
  ;(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId)
  interaction.begin(o.id, handle, event)
}

function onPointerMove(event: PointerEvent) {
  if (drawing.value) drawing.value.to = point(event)
  interaction.move(event)
}

/** The release: one change (a move, a resize or a turn) is sent, and what was tried stays on screen until the answer is in. */
/** The object of a selection of several that a press took, until the release. */
let pressedInSelection: string | null = null
async function onPointerUp() {
  if (drawing.value) return finishDrawing()
  const pressed = pressedInSelection
  pressedInSelection = null
  const change = await interaction.release()
  if (pressed && !change) return void session.select(pressed)
  turning.sayReleased(change)
}

// ------------------------------------------------------------------------------ turning (D1021, D1024)
/** Turning the selected object: its handle, Format ▸ Rotate (in the context menu too) and Rotate By…
 * (`lib/object-turning.ts`, the same in all three apps). Rotate By…'s angles are previews on the slide until Done. */
const turning = useObjectTurning(
  {
    t,
    angleOf: (id) => slideObject(id)?.rotation ?? null,
    turns: (id) => {
      const o = slideObject(id)
      return !!o && turnsNow(o)
    },
    turnable: handleTurns,
    get readonly() {
      return readonly.value
    },
    tellLookOnly: () => session.tellLookOnly(),
    turn: turnTo,
    select: (id) => session.select(id),
    rectOf: (id) => area.value?.querySelector(`[data-id="${CSS.escape(id)}"]`)?.getBoundingClientRect() ?? null,
    focus: () => area.value?.focus({ preventScroll: true }),
  },
  interaction,
)
/** What a screen reader is told about a turn, and the Rotate By… popover that is open. */
const { said: turnSaid, rotating } = turning
const onTurnDown = (event: PointerEvent) => selected.value && turning.handleDown(event, selected.value.id)
const onTurnKey = (event: KeyboardEvent) => selected.value && turning.handleKey(event, selected.value.id)
const quarter = (direction: 1 | -1, id: string | null = state.selected) => turning.quarter(direction, id)
const openRotateBy = (id: string | null = state.selected, at?: { x: number; y: number }) => turning.openRotateBy(id, at)

/** A press on the slide itself, not on an object: a frame is drawn from there (D1745); let go where it began, nothing is
 * selected any more. */
async function onSlideDown(event: PointerEvent) {
  if (event.button !== 0) return
  inside.value = [] // a press beside the group gone into comes out of it
  ;(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId)
  const from = point(event)
  drawing.value = { from, to: from }
  await commitEdit()
  area.value?.focus({ preventScroll: true })
}

// ------------------------------------------------------------------------------ right-click context menu
/** The object a right click opened the menu for, and where — not necessarily `selected`'s object once a second
 * right click lands on a different one while the first's menu is still fading, so this is tracked on its own. An
 * empty id is the slide itself, pressed away from any object (D1619). */
const contextMenu = ref<{ x: number; y: number; id: string; ids?: string[] } | null>(null)
const contextItems = computed<MenuItem[]>(() => {
  const at = contextMenu.value
  if (!at) return []
  if (!at.id) return props.menuOf('slide', { 'format.describe': { run: () => void nameDialog.open(state.activeSlide) } })
  const o = slideObject(at.id) ?? null
  if (!o) return []
  // the menu of an object of a selection of several acts on all of them, where it acts at all (D1745)
  const all = at.ids ?? (several.value.length && state.selection.includes(o.id) ? [...state.selection] : null)
  const oneOnly = () => oneObjectOnly(!!all, t)
  const items = props.menuOf('object', {
    ...objectHandlers(t, {
      describe: { run: () => openDescribe(o.id), notNow: oneOnly },
      editText: { run: () => void beginEdit(o.id), notNow: oneOnly },
      styleMenu: () => (styleMenu.value = { x: at.x, y: at.y }),
      styleNotNow: () => oneOnly() ?? (o.kind === 'group' ? t('A group has no style of its own; its objects keep theirs.') : null),
      rotateBy: () => openRotateBy(o.id, { x: at.x, y: at.y }),
      remove: () => void (all ? session.removeObjects(all) : session.removeObject(o.id)),
      // any object goes onto the clipboard, several and a group too (D1751)
      clip: { cut: () => void clip.cut(), copy: () => void clip.copy() },
    }),
    'format.bring-to-front': { run: () => void session.restackObjects(all ?? [o.id], 'front') },
    'format.send-to-back': { run: () => void session.restackObjects(all ?? [o.id], 'back') },
    'format.objects-here': { run: () => openObjectsHere(at.x, at.y, o.id), notNow: oneOnly },
    'format.group': { run: () => void session.group(all ?? [o.id]) },
    'format.ungroup': { run: () => void session.ungroup(o.id) },
    'edit.release-from-grid': { run: () => void session.setSnap?.(o.id, false) },
  })
  if (o.kind !== 'chart' || all || !isOnSlide(state.objects[o.id])) return items
  // a chart's own entries, last (Chart…, D1876, and Move to Sheet, D1869): not for a member of a group nor several objects (D1756); creates has none
  const chart = props.menuOf('chart-on-slide', {
    'edit.change-chart': { run: () => emit('change-chart', o.id) },
    'edit.move-to-sheet': { run: () => emit('move-to-sheet', o.id) },
  })
  return joinedMenus(items, chart)
})

// ------------------------------------------------------------------------------ the Objects here list (D1742, D1744)
/** The list, where it is open: the stack it shows (the slide, or the group gone inside), the objects that lay at the
 * spot it was opened for, whether it shows the whole stack instead, and the groups opened in it. */
const objectsHere = ref<{ x: number; y: number; stack: string; spot: string[]; whole: boolean; opened: Set<string>; focus: string | null } | null>(null)
/** The order a row being dragged would give its stack, drawn on the slide until it is let go or put back. */
const listPreview = ref<{ stack: string; ids: string[] } | null>(null)
/** The row pointed at or focused: its object is outlined on the slide, also where others cover it. */
const listPointed = ref<string | null>(null)
const listSaid = ref('')
/** Who holds an object (its outermost group, D1749), if a colleague does. */
function heldBy(id: string): { user: string; color: string } | null {
  const other = others.value.find((x) => x.locked && x.id === outerOf(id))
  return other ? { user: other.user, color: colorOf(state, other.user) } : null
}
const heldIn = (ids: readonly string[]) => ids.filter((id) => heldBy(id))
const listRowsNow = computed<ObjectsListRow[]>(() => {
  const at = objectsHere.value
  if (!at) return []
  const stack = state.order[at.stack] ?? []
  // what lay at the spot, as its stack has it now: a group made of rows there is a row there (D1750)
  const ids = at.whole ? stack : rowsHere(state, at.stack, at.spot)
  return listRows(state, at.stack, ids, at.opened).map((row) => {
    const o = state.objects[row.id]!
    return { ...row, open: at.opened.has(row.id), name: nameOf(row.id), kind: o.kind, kindLabel: thingKindLabel(o.kind), heldBy: heldBy(row.id) }
  })
})
/** The objects drawn under a point of the window, front first as the page draws them. */
function drawnAt(x: number, y: number): string[] {
  return document
    .elementsFromPoint(x, y)
    .map((el) => el.closest<HTMLElement>('.obj'))
    .filter((el): el is HTMLElement => !!el && !!area.value?.contains(el))
    .map((el) => el.dataset.id!)
}
/** What lies at a point, a group counted once (inside a group, its members): the rows the list would have there. */
const hereAt = (x: number, y: number) => rowsHere(state, insideOf.value ?? state.activeSlide, drawnAt(x, y))
/** Open the list for a point of the window; `focus` is the row to start on. */
function openObjectsHere(x: number, y: number, focus: string | null = null) {
  const spot = hereAt(x, y)
  contextMenu.value = null
  objectsHere.value = { x, y, stack: insideOf.value ?? state.activeSlide, spot, whole: spot.length === 0, opened: new Set(), focus: focus ?? spot[0] ?? null }
}
/** The middle of an object as the window shows it: where the keyboard opens the list for it (D1744). */
function middleOf(id: string): { x: number; y: number } | null {
  const el = area.value?.querySelector(`[data-testid=selected-frame][data-id="${CSS.escape(id)}"]`) ?? area.value?.querySelector(`.obj[data-id="${CSS.escape(id)}"]`)
  const box = el?.getBoundingClientRect()
  return box ? { x: box.left + box.width / 2, y: box.top + box.height / 2 } : null
}
/** Format ▸ Arrange ▸ Objects here… and Shift+F10: the list for the middle of the selected object, its row focused. */
function objectsHereOfSelected(): boolean {
  const o = selected.value
  const at = o && middleOf(o.id)
  if (!o || !at) return false
  openObjectsHere(at.x, at.y, o.id)
  return true
}
function closeObjectsHere() {
  objectsHere.value = null
  listForming.value = null
  listPreview.value = null
  listPointed.value = null
  listSaid.value = ''
  area.value?.focus({ preventScroll: true })
}
/** A row chosen: its object is selected (a member inside its groups), and the list closes. */
async function selectFromList(id: string) {
  const at = objectsHere.value
  const way: string[] = []
  for (let o = state.objects[id]; o?.anchor.kind === 'group' && o.anchor.holder !== at?.stack; o = state.objects[o.anchor.holder]) way.unshift(o.anchor.holder)
  closeObjectsHere()
  inside.value = [...inside.value, ...way]
  await session.select(id)
}
/** The object's menu for a row (or the rows chosen), over the list; the list is not the selection. */
function menuFromList(ids: string[], x: number, y: number) {
  contextMenu.value = { x, y, id: ids[0]!, ids: ids.length > 1 ? ids : undefined }
}
async function commitFromList(_stack: string, ids: string[], moved: string) {
  listPreview.value = null
  if (readonly.value) return session.tellLookOnly()
  if (!(await session.reorderObjects(ids))) return
  listSaid.value = placeSaid(t, session.stackPlace(moved), nameOf(moved))
}
function toggleListGroup(id: string) {
  const at = objectsHere.value
  if (!at) return
  const opened = new Set(at.opened)
  if (!opened.delete(id)) opened.add(id)
  objectsHere.value = { ...at, opened }
}
function toggleListWhole() {
  const at = objectsHere.value
  if (at) objectsHere.value = { ...at, whole: !at.whole }
}
/** The dragged row and the row it rests on, while a group forms (D1750). */
const listForming = ref<{ dragged: string; target: string } | null>(null)
/** The outlines drawn on the slide for the list: the row pointed at, or both objects of a group forming (turned with
 * them), and then the dotted box of the group they would make. */
const listOutlines = computed(() => {
  const ids = listForming.value ? [listForming.value.dragged, listForming.value.target] : listPointed.value ? [listPointed.value] : []
  return ids.flatMap((id) => {
    const at = pagePlace(state, id)
    return at ? [{ id, frame: at as Frame, rotation: at.rotation }] : []
  })
})
const formingBox = computed(() => {
  if (!listForming.value || listOutlines.value.length < 2) return null
  return boxAround(listOutlines.value.map((o) => outlineBox(o.frame, o.rotation)))
})
/** What a new group would be called, as the server names it (asked when a group starts forming in the list). */
const formingName = ref('')
watch(listForming, async (forming) => {
  formingName.value = ''
  if (forming) formingName.value = (await session.freeName('group')) ?? ''
})
/** What a drop would make: a new group, or the group the other one joins (exactly one of the two is a group). */
const formingLabel = computed(() => {
  const f = listForming.value
  if (!f) return ''
  const [a, b] = [state.objects[f.dragged], state.objects[f.target]]
  const groups = [a, b].filter((o) => o?.kind === 'group')
  if (a && b && a.anchor.holder === b.anchor.holder && groups.length === 1) return t('Add to {group}', { group: nameOf(groups[0]!.id) })
  return formingName.value
})
/** Tell what was made, with Undo; a join also offers to make a new group of both instead (D1750). */
function told(text: string, undoAlso: readonly { label: string; run: () => void }[] = []) {
  listSaid.value = text
  session.notice(text, 'info', [{ label: t('Undo'), run: () => void session.undo() }, ...undoAlso])
}
async function dropFromList(dragged: string, target: string) {
  listForming.value = null
  const names = { a: nameOf(target), b: nameOf(dragged) }
  const done = await session.dropObject(dragged, target)
  if (!done) return
  if (done.joined) {
    const other = done.joined === dragged ? target : dragged
    const group = done.joined
    const both = async () => (await session.undo()) && (await session.group([group, other]))
    return told(t('{object} added to {group}', { object: nameOf(other), group: nameOf(group) }), [{ label: t('New group of both'), run: () => void both() }])
  }
  told(t('{group} made from {a} and {b}', { group: nameOf(done.group ?? ''), ...names }))
}
async function takeOutFromList(id: string) {
  const group = nameOf(state.objects[id]?.anchor.holder ?? '')
  const done = await session.takeOutObject(id)
  if (!done) return
  // it lay where its group lay: it stays a row of the list, now of the group's stack
  const at = objectsHere.value
  if (at && !at.spot.includes(id)) objectsHere.value = { ...at, spot: [...at.spot, id] }
  told(done.gone ? t('{group} had one object left and is gone.', { group }) : t('{object} taken out of {group}', { object: nameOf(id), group }))
}
/** The rows chosen, grouped by the key of Group (D1744): what was made is said. */
async function groupFromList(ids: string[]) {
  const made = await session.group(ids)
  if (!made) return
  const group = nameOf(made)
  told(ids.length === 2 ? t('{group} made from {a} and {b}', { group, a: nameOf(ids[0]!), b: nameOf(ids[1]!) }) : t('{group} made from {count} objects', { group, count: ids.length }))
}

// ------------------------------------------------------------------------------ the style menu (E9.7, D203)
/** Where the style menu is open, if it is. The menu itself is the one every app uses; what it styles is whatever
 * `objectStyleHost` says is selected, so this component only has to say where to put it. */
const styleMenu = ref<{ x: number; y: number; mode?: 'edit' | 'apply' } | null>(null)
const styleHost = objectStyleHost({
  get readOnly() {
    return session.readOnly
  },
  get styles() {
    return session.styleViews()
  },
  get roles() {
    return state.palette?.roles ?? []
  },
  get readings() {
    return state.palette?.readings ?? []
  },
  get selected() {
    return slideObject(state.selected) ?? null
  },
  get model() {
    return state.styleModel
  },
  get bodies() {
    return session.bodies()
  },
  applyStyle: (targets, style, slot) => session.applyStyle(targets, style, slot),
  changeStyle: (style, edit) => session.changeStyle(style, edit),
  deviateStyle: (parent, targets, slot, edit) => session.deviateStyle(parent, targets, slot, edit),
  renameStyle: (style, name) => session.renameStyle(style, name),
  checkCss: (text) => session.checkCss(text),
  setRole: (role, colour) => session.setRole(role, colour),
})

/** Format ▸ Edit this style…, Apply style… and Shift+F10: beside the selected object, so it stays in view. */
function openStyleMenu(at?: { x: number; y: number }, mode: 'edit' | 'apply' = 'edit') {
  if (!state.selected) return
  const el = area.value?.querySelector(`[data-id="${CSS.escape(state.selected)}"]`)
  const where = at ?? (el ? besideRect(el.getBoundingClientRect(), mode === 'apply' ? 280 : 360, window.innerWidth) : { x: 120, y: 160 })
  styleMenu.value = { ...where, mode }
}
/** A picture's properties are reached from its Style… (D1225, workbook "To decide" #13), not from an entry of their own. */
const pictureProperties = computed(() => {
  const o = selected.value
  return o?.kind === 'image'
    ? () => {
        styleMenu.value = null
        propertiesFor.value = o.id
      }
    : undefined
})
function closeContextMenu() {
  contextMenu.value = null
}

// ------------------------------------------------------------------------------ image properties dialog
/** The image a right-click's "Properties" opened the dialog for (follow-up, 2026-11-07) — tracked separately from
 * `contextMenu`/`selected` since the menu itself has already closed by the time the dialog is showing. */
const propertiesFor = ref<string | null>(null)
const propertiesObject = computed(() => (slideObject(propertiesFor.value) ?? null))
// ------------------------------------------------------------------------------ describing an object (BITV 1.1.1)
/** Name & describe… (D1317): Format ▸ Name & describe…, Ctrl+Alt+D, or the context menu's "Name & describe…". The state
 * is kept here, since the context menu has closed by the time the dialog shows. */
const nameDialog = useNameAndDescribe(session, () => area.value?.focus({ preventScroll: true }))
function openDescribe(id: string | null = state.selected) {
  if (!id || !slideObject(id)) return
  if (readonly.value) return session.tellLookOnly()
  void nameDialog.open(id)
}

/** Was showing the browser's own menu here (Back, Inspect, …) over a shape, a text box or a picture — the bug
 * this fixes. Shift + right button still gets the browser's own menu, the same escape hatch `TextEditor.vue`'s
 * `onContextMenu` already gives composes, and editing text keeps its own menu too (spelling, …), same as before. */
function onObjectContext(event: MouseEvent, drawn: SlideObject) {
  if (event.shiftKey || editing.value?.id === drawn.id) return
  event.preventDefault()
  event.stopPropagation()
  // more than one object (a group counted once) under the pointer: the list of them, and nothing is selected (D1742)
  if (hereAt(event.clientX, event.clientY).length > 1) return openObjectsHere(event.clientX, event.clientY)
  const o = slideObject(pressTarget(drawn.id)) ?? drawn
  if (!(several.value.length && state.selection.includes(o.id))) session.select(o.id) // a press on the selection keeps it
  contextMenu.value = { x: event.clientX, y: event.clientY, id: o.id }
}
/** A right press on the slide away from any object: the slide's own menu, as its tab's (D1619). */
function onSlideContext(event: MouseEvent) {
  if (event.shiftKey || editing.value) return
  event.preventDefault()
  session.select(null)
  contextMenu.value = { x: event.clientX, y: event.clientY, id: '' }
}

// ------------------------------------------------------------------------------ editing text
const editing = ref<{ id: string; text: string } | null>(null)
const setEditor = (el: unknown) => {
  editor.value = (el as { focus(): void; take(): string; caretOffset(): number } | null) ?? null
}

async function beginEdit(id: string | null = state.selected) {
  const o = slideObject(id) ?? null
  // a slide's picture box (E10.27): a double click or Enter chooses the picture it holds, with Insert ▸ Image
  if (o && o.kind === 'image' && !editing.value && session.placeholderOf?.(o.id)) {
    if (readonly.value) return session.tellLookOnly()
    await session.select(o.id)
    if (state.selected === o.id) emit('picture-box', o.id)
    return
  }
  // a picture and a chart have no text to write; a group's members are reached by going inside it, which comes later
  if (!o || editing.value || containerEditing.value || o.kind === 'image' || o.kind === 'chart' || o.kind === 'group') return
  if (readonly.value) return session.tellLookOnly()
  await session.select(o.id)
  if (state.selected !== o.id) return // a colleague holds it
  if (o.kind === 'container') {
    containerEditing.value = o.id // its text is the definition's, in an editor of its own
    return
  }
  if (o.paragraph?.generated) {
    emit('agenda', o.id) // an agenda has no words to type (E9.31): its options open instead
    return
  }
  editing.value = { id: o.id, text: wordsOf(o) }
  await nextTick()
  editor.value?.focus()
}

/** Take the words of the editor (`text`, or what it holds now for a press elsewhere) as typing: only what differs
 * from the box's words is written, so the rest keeps its writer (step G). */
async function commitEdit(text?: string) {
  const e = editing.value
  if (!e) return
  const words = text ?? editor.value?.take() ?? e.text
  editing.value = null
  area.value?.focus({ preventScroll: true })
  const current = slideObject(e.id)
  // Words that are one fenced block (```latex … ```) of a type the server makes become a container (D560)
  if (current && current.kind === 'text' && (await session.fenceToContainer?.(e.id, words))) return
  if (current && words !== wordsOf(current)) await session.writeWords(e.id, words)
}

/** Where a reference goes (step H): at the caret of the words being edited (they are taken first), else at the end
 * of the selected object's words; with the point on the window to open the picker at. `null` for no words. */
async function referencePlace(): Promise<{ id: string; offset: number; x: number; y: number } | null> {
  const id = editing.value?.id ?? state.selected
  const o = slideObject(id) ?? null
  if (!id || !o?.paragraph || o.paragraph.generated) return null
  const rect = document.querySelector<HTMLElement>(`.obj[data-id="${CSS.escape(id)}"]`)?.getBoundingClientRect()
  const offset = editing.value ? (editor.value?.caretOffset() ?? 0) : o.paragraph.text.length
  if (editing.value) await commitEdit()
  return { id, offset, x: rect ? rect.left : 200, y: rect ? rect.bottom + 6 : 200 }
}

function cancelEdit() {
  if (!editing.value) return
  editing.value = null
  area.value?.focus({ preventScroll: true })
}

// ------------------------------------------------------------------------------ keys

// Writing into a text box is a person going on from where a reference took them (D1312); a click on the slide is the same.
watch(
  () => editing.value || containerEditing.value,
  (now) => {
    if (now) session.clearBack()
  },
)
async function onKey(event: KeyboardEvent) {
  const o = selected.value
  if (editing.value || containerEditing.value) return
  if (keysAreTheirs(event.target as HTMLElement)) return // a dialog or a popover on the slide (Name & describe…, Rotate by…) has its own keys: Backspace edits the name, the arrows move its cursor (UX-78)
  if (event.key === 'Escape') {
    if (turning.cancel()) return
    if (inside.value.length) return void comeOut()
    return void session.select(null)
  }
  // Tab walks through the objects as Select next object does, and leaves the slide after the last one (D1740)
  if (event.key === 'Tab' && !event.ctrlKey && !event.altKey && !event.metaKey && !several.value.length) {
    if (stepObject(event.shiftKey ? -1 : 1, false)) event.preventDefault()
    return
  }
  if (several.value.length) return onKeySeveral(event)
  if (!o) return
  if ((event.key === 'F10' && event.shiftKey) || event.key === 'ContextMenu') {
    // as a right press at the object's middle: the list where more than one lies, else its menu (D1744)
    event.preventDefault()
    const at = middleOf(o.id)
    if (!at) return
    if (hereAt(at.x, at.y).length > 1) return openObjectsHere(at.x, at.y, o.id)
    contextMenu.value = { x: at.x, y: at.y, id: o.id } // (its first entry takes the focus: v-menu-keys)
    return
  }
  if (event.key === 'Enter' || event.key === 'F2') {
    event.preventDefault()
    if (o.kind === 'group') return void goInside(o.id, lastPressed)
    return void beginEdit()
  }
  if (readonly.value) return tellIfAChange(event)
  if (event.key === 'Delete' || event.key === 'Backspace') {
    event.preventDefault()
    return void session.removeObject(o.id)
  }
  const by = nudgeOf(event)
  if (by) {
    event.preventDefault()
    const f = o.rotation ? moveTurned(slideFrame(o), o.rotation, by[0], by[1], null) : moveFrame(slideFrame(o), by[0], by[1])
    if (f.x !== o.anchor.x || f.y !== o.anchor.y) await moveTo(o.id, f.x, f.y)
  }
}

/** A viewer's Delete or arrow on what is selected: nothing changes, and she is told why (UX-69). */
function tellIfAChange(event: KeyboardEvent) {
  if (event.key !== 'Delete' && event.key !== 'Backspace' && !nudgeOf(event)) return
  event.preventDefault()
  session.tellLookOnly()
}

/** Delete and the arrows for a selection of several: one step each, the selection kept on the slide as a whole. */
async function onKeySeveral(event: KeyboardEvent) {
  if (readonly.value) return tellIfAChange(event)
  if (event.key === 'Delete' || event.key === 'Backspace') {
    event.preventDefault()
    return void session.removeObjects(state.selection)
  }
  const by = nudgeOf(event)
  const box = selectionBox()
  if (!by || !box) return
  event.preventDefault()
  const to = moveFrame(box, by[0], by[1])
  await moveSelectionBy(to.x - box.x, to.y - box.y)
}

defineExpose({ selectAll, stepObject, objectsHere: objectsHereOfSelected, describeSlide: () => void nameDialog.open(state.activeSlide), paste: () => clip.paste(), focus: () => area.value?.focus(), beginEdit, openStyleMenu, openDescribe, quarter, openRotateBy, referencePlace })

</script>

<template>
  <div
    ref="area"
    class="area"
    tabindex="0"
    :aria-label="t('slide')"
    @pointerdown.capture="session.clearBack()"
    @keydown="onKey"
    @pointermove="onPointerMove"
    @pointerup="onPointerUp"
    @pointercancel="onPointerUp"
  >
    <div
      ref="slideEl"
      class="slide"
      :class="{ grid: props.showGrid }"
      data-testid="slide"
      :data-slide="state.activeSlide"
      :style="{ width: px(SLIDE_W), height: px(SLIDE_H), ...gridStyle }"
      @pointerdown="onSlideDown"
      @contextmenu="onSlideContext"
    >
      <!-- the objects front first, as a screen reader reads them; each is painted at its place in the stack (D1740) -->
      <div class="objects">
      <div
        v-for="{ o, z } in listed"
        :key="o.id"
        class="obj"
        :class="[o.kind, { selected: state.selection.includes(o.id), veiled: veiled(o.id), empty: wordsOf(o) === '' && !o.paragraph?.generated, placeholder: !!purposeOf(o) }, replayClass(o.id)]"
        :style="{ ...boxStyle(o), zIndex: z }"
        :data-id="o.id"
        :data-thing="o.id"
        :data-group="outerOf(o.id) === o.id ? undefined : outerOf(o.id)"
        :aria-label="label(o)"
        :aria-describedby="read(o).description ? `described-${o.id}` : undefined"
        role="button"
        @pointerdown="onObjectDown($event, o)"
        @dblclick.stop="onDouble(o)"
        @contextmenu="onObjectContext($event, o)"
      >
        <span v-if="read(o).description" :id="`described-${o.id}`" class="sr-only">{{ read(o).description }}</span>
        <span v-if="purposeOf(o)" class="purpose" :class="{ inside: frameOf(o).y * scale < 22 }" aria-hidden="true">{{ placeholderLabel(o, state.styles) }}</span>
        <img v-if="o.kind === 'image' && o.ref" class="picture" :class="{ fill: fillsItsFrame(o) }" :src="pictureSrc(o)" alt="" draggable="false" >
        <!-- the place of a picture (D1543): a picture placeholder, or a slide's box for one that holds none yet -->
        <div v-else-if="o.kind === 'image'" class="picture-place"><span class="hint">{{ pictureHint() }}</span></div>
        <template v-else-if="o.kind === 'chart'">
          <!-- drawn in slide units and scaled with the slide, so that it looks the same at every size of the window -->
          <div v-if="session.figures && o.ref" class="chart" :style="{ transform: `scale(${scale})` }">
            <ChartView :session="session.figures" :chart-id="o.ref" :width="frameOf(o).w" :height="frameOf(o).h" />
          </div>
        </template>
        <template v-else-if="o.kind === 'container'">
          <ContainerEditor
            v-if="containerEditing === o.id && faceOf(o)"
            :text="faceOf(o)!.definition.source"
            :label="faceOf(o)!.label"
            :turn="rotationOf(o)"
            @commit="commitContainer(o, $event)"
            @cancel="cancelContainer"
          />
          <ContainerFace v-else-if="faceOf(o)" :src="faceOf(o)!.src" :status="faceOf(o)!.status" :label="faceOf(o)!.label" />
        </template>
        <template v-else>
          <svg v-if="outline(o)" class="shape" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
            <path :d="outline(o)!.path" vector-effect="non-scaling-stroke" :style="paintCss(o)" />
          </svg>
          <div class="words" :style="textStyle(o)">
            <span v-if="wordsOf(o) === '' && o.kind === 'text' && !o.paragraph?.generated && editing?.id !== o.id" class="hint">{{ emptyHint(o) }}</span>
            <ParagraphWords v-else-if="editing?.id !== o.id" :text="wordsOf(o)" :marks="marksOf(o.id)" :marker="session.markOf?.(o.id)?.marker" :indent="session.markOf?.(o.id)?.indent" :entries="session.agendaOf?.(o.id)" :leader="o.paragraph?.generated?.leader" :shown="state.referenced[o.id] ?? null" />
          </div>
          <ParagraphEditor
            v-if="editing?.id === o.id"
            :ref="setEditor"
            class="editor"
            :text="editing.text"
            :label="t('text of the object')"
            :marker="session.markOf?.(o.id)?.marker"
            :indent="session.markOf?.(o.id)?.indent"
            :shown="state.referenced[o.id] ?? null"
            :style="editorStyle(o)"
            @commit="commitEdit"
            @cancel="cancelEdit"
          />
        </template>
      </div>
      </div>

      <!-- what colleagues have selected: their colour and name -->
      <template v-for="other in others" :key="`${other.user}:${other.id}`">
        <OtherOnObject v-if="slideObject(other.id)" :other="other" :color="colorOf(state, other.user)" :style="boxStyle(slideObject(other.id)!)" />
      </template>

      <!-- my selection and its handles -->
      <div v-if="selected && selectedFrame" class="mine" data-testid="selected-frame" :data-id="selected.id" :aria-label="label(selected)" :style="{ left: px(selectedFrame.x), top: px(selectedFrame.y), width: px(selectedFrame.w), height: px(selectedFrame.h), ...turnCss(selectedTurn) }">
        <ObjectFrame :handles="handles" :turnable="turnable" :turn="selectedTurn" :turning="interaction.turningNow(selected.id)" :below="handleBelow" @handle="onHandleDown" @turn-down="onTurnDown" @turn-key="onTurnKey" />
      </div>
      <!-- its name, on a chip above the top-left corner of its outline; a click changes it (E10.35, D1752) -->
      <div v-if="selected && nameChipAt && !several.length" class="name-chip" data-testid="name-chip" :data-id="selected.id" :style="{ left: px(nameChipAt.x), top: px(nameChipAt.y) }" @pointerdown.stop>
        <NameField :name="nameOf(selected.id)" :editable="!readonly" :rename="(name) => session.renameThing(selected!.id, name)" @empty="nameKept(selected!.id)" />
      </div>
      <!-- several selected: each its frame, without handles to scale or turn (D1745) -->
      <div v-for="o in several" :key="`several:${o.id}`" class="mine several" data-testid="selected-frame" :style="boxStyle(o)">
        <ObjectFrame :handles="[]" :turnable="false" :turn="rotationOf(o)" :turning="false" :below="false" />
      </div>
      <!-- the anchor's pin, named in words; a press on another object's pin makes that one the anchor (D2502) -->
      <template v-if="arranging && showPins">
        <button
          v-for="o in several"
          :key="`pin:${o.id}`"
          type="button"
          class="pin"
          :class="{ anchor: o.id === anchorId }"
          data-testid="anchor-pin"
          :data-id="o.id"
          :aria-pressed="o.id === anchorId"
          :aria-label="o.id === anchorId ? t('{name} is the anchor', { name: nameOf(o.id) }) : t('Make {name} the anchor', { name: nameOf(o.id) })"
          :title="o.id === anchorId ? t('The anchor: the others line up with it') : t('Make this the anchor')"
          :style="{ left: px(outlineBox(slideFrame(o), o.rotation).x), top: px(outlineBox(slideFrame(o), o.rotation).y) }"
          @pointerdown.stop
          @click="pinned = o.id"
        >
          <svg viewBox="0 0 12 12" width="10" height="10" aria-hidden="true"><path d="M6 1.5a2.5 2.5 0 0 1 1 4.8V10L6 11 5 10V6.3a2.5 2.5 0 0 1 1-4.8z" fill="currentColor" /></svg>
          <span v-if="o.id === anchorId">{{ t('Anchor') }}</span>
        </button>
      </template>
      <ArrangeBar
        v-if="arrangeAt"
        ref="arrangeBar"
        :style="arrangeStyle"
        :to="alignTo"
        :fixed="gapFixed"
        :gap="gapSize"
        :said="alignSaid"
        :count="chosen.length"
        @to="(to) => (alignTo = to)"
        @fixed="(fixed) => (gapFixed = fixed)"
        @gap="(gap) => (gapSize = gap)"
        @align="alignSelection"
        @distribute="distributeSelection"
        @size="sizeSelection"
        @step="stepSelection"
        @swap="swapSelection"
        @preview="(what) => (previewed = what)"
      />
      <!-- the content area the objects line up with, while they do (D2509) -->
      <div
        v-if="contentShown"
        class="content-area"
        data-testid="content-area"
        aria-hidden="true"
        :style="{ left: px(contentShown.x), top: px(contentShown.y), width: px(contentShown.w), height: px(contentShown.h) }"
      />
      <!-- the preview: where the objects will go, dashed, and the line they meet at; nothing has moved yet (E10.37) -->
      <template v-if="arrangePreview">
        <div
          v-for="g in arrangePreview.ghosts"
          :key="`ghost:${g.id}`"
          class="ghost"
          data-testid="align-ghost"
          :data-id="g.id"
          aria-hidden="true"
          :style="{ left: px(g.box.x), top: px(g.box.y), width: px(g.box.w), height: px(g.box.h) }"
        />
        <div
          v-if="arrangePreview.line"
          class="ghost-line"
          :class="arrangePreview.line.across ? 'across' : 'down'"
          data-testid="align-line"
          aria-hidden="true"
          :style="arrangePreview.line.across ? { top: px(arrangePreview.line.at) } : { left: px(arrangePreview.line.at) }"
        />
      </template>
      <!-- the object of the row pointed at in the Objects here list, drawn over what covers it (D1742) -->
      <div
        v-for="o in listOutlines"
        :key="o.id"
        class="listed"
        data-testid="listed-outline"
        :data-id="o.id"
        aria-hidden="true"
        :style="{ left: px(o.frame.x), top: px(o.frame.y), width: px(o.frame.w), height: px(o.frame.h), ...turnCss(o.rotation) }"
      />
      <div
        v-if="formingBox"
        class="listed forming"
        data-testid="forming-box"
        aria-hidden="true"
        :style="{ left: px(formingBox.x), top: px(formingBox.y), width: px(formingBox.w), height: px(formingBox.h) }"
      />
      <!-- the frame being drawn on the empty slide -->
      <div v-if="drawn" class="drawn" aria-hidden="true" :style="{ left: px(drawn.x), top: px(drawn.y), width: px(drawn.w), height: px(drawn.h) }" />
    </div>

    <p class="way" data-testid="way" role="status">{{ insideOf ? way : '' }}</p>
    <p class="sr" role="status" aria-live="polite">{{ turnSaid }}</p>
    <RotatePopover v-if="rotating && rotatePreview" :x="rotating.x" :y="rotating.y" :rotation="rotatePreview.from" @preview="turning.previewRotateBy" @done="turning.doneRotateBy" @cancel="turning.cancelRotateBy" />
    <ObjectsList
      v-if="objectsHere"
      :x="objectsHere.x"
      :y="objectsHere.y"
      :rows="listRowsNow"
      :whole="objectsHere.whole"
      :whole-count="(state.order[objectsHere.stack] ?? []).length"
      :focus="objectsHere.focus"
      :read-only="readonly"
      :said="listSaid"
      :forming-label="formingLabel"
      :rename="(id, name) => session.renameThing(id, name)"
      @close="closeObjectsHere"
      @select="selectFromList"
      @menu="menuFromList"
      @point="listPointed = $event"
      @preview="(stack, ids) => (listPreview = ids ? { stack, ids } : null)"
      @commit="commitFromList"
      @open="toggleListGroup"
      @whole="toggleListWhole"
      @forming="(dragged, target) => (listForming = dragged && target ? { dragged, target } : null)"
      @drop="dropFromList"
      @take-out="takeOutFromList"
      @group="groupFromList"
      @ungroup="(id) => void session.ungroup(id)"
      @empty="listSaid = t('A name cannot be empty.')"
    />
    <ContextMenu v-if="contextMenu" :x="contextMenu.x" :y="contextMenu.y" :items="contextItems" :label="contextMenu.id ? t('Object menu') : t('Slide menu')" @close="closeContextMenu" />
    <StyleMenu v-if="styleMenu" :host="styleHost" :x="styleMenu.x" :y="styleMenu.y" :mode="styleMenu.mode" :properties="pictureProperties" @close="styleMenu = null" @styles="((styleMenu = null), emit('styles'))" />
    <NameAndDescribeDialog v-if="nameDialog.details.value" :details="nameDialog.details.value" :taken="nameDialog.taken.value" :refused="nameDialog.refused.value" @save="nameDialog.save" @close="nameDialog.close" />
    <ImagePropertiesDialog v-if="propertiesObject" :session="session" :object="propertiesObject" @close="propertiesFor = null" />
  </div>
</template>

<style scoped>
.area {
  position: relative; /* the way into a group is shown at its top left */
  display: grid;
  place-items: center;
  overflow: hidden;
  background: color-mix(in srgb, var(--ink) 6%, var(--paper));
  outline: none;
  min-width: 0;
  min-height: 0;
  touch-action: none;
}
.slide {
  position: relative;
  background: #fff;
  box-shadow: var(--shadow);
  overflow: hidden;
  user-select: none;
}
.slide.grid {
  /* E10.15: a helper the view draws, never part of the slide itself — background-position/-size only, so it
   * never shows up in anything that exports or prints the slide's own content. */
  background-image: linear-gradient(to right, var(--grid) 1px, transparent 1px), linear-gradient(to bottom, var(--grid) 1px, transparent 1px);
  background-position: -1px -1px;
}
.objects {
  position: absolute;
  inset: 0;
  isolation: isolate; /* the objects' places in the stack stay under what is drawn over them (frames, chips) */
  pointer-events: none;
}
.obj {
  position: absolute;
  cursor: default;
  pointer-events: auto;
}
.obj.selected {
  cursor: move;
}
.obj.text.empty:not(.selected) {
  outline: 1px dashed var(--line);
}
.obj.text:hover {
  outline: 1px dashed var(--line);
}
.shape {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  overflow: visible;
}
.chart {
  position: absolute;
  top: 0;
  left: 0;
  transform-origin: 0 0;
  pointer-events: none;
}
.picture {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: contain;
  pointer-events: none;
  user-select: none;
}
/* a picture in a picture box fills the placeholder's frame, cut to fill and never stretched (E10.27) */
.picture.fill {
  object-fit: cover;
}
.words {
  position: absolute;
  overflow: hidden;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  pointer-events: none;
}
.obj.placeholder:not(.selected) {
  outline: 1.5px dashed var(--apricot-dark);
}
.obj.placeholder .words {
  opacity: 0.65; /* a placeholder's words are its hint (D1542); 5.3:1 on white, over the 4.5:1 of BITV 1.4.3 */
}
/* "Left list · Body text": what a placeholder is for, in words, not only by dashes or colour; above the frame, so
 * that the hint stays readable, and inside it at the top right only where the slide's edge would cut it */
.purpose {
  position: absolute;
  bottom: calc(100% + 3px);
  left: 0;
  z-index: 1;
  padding: 0 6px;
  border-radius: 999px;
  background: var(--purpose-input);
  color: var(--ink);
  font-size: 11px;
  line-height: 18px;
  white-space: nowrap;
  pointer-events: none;
}
.purpose.inside {
  top: 2px;
  right: 2px;
  bottom: auto;
  left: auto; /* the words begin at the top left */
}
.picture-place {
  position: absolute;
  inset: 0;
  display: grid;
  place-items: center;
  outline: 1px dashed var(--line-field); /* 3.1:1 on white: the frame shows where a picture goes (BITV 1.4.11) */
}
.hint {
  color: var(--muted);
  font-style: italic;
  font-size: 0.7em;
}
.editor {
  position: absolute;
  border: none;
  outline: 2px solid var(--iris);
  background: rgb(255 255 255 / 85%);
  margin: 0;
  padding: 0;
  overflow: hidden;
  pointer-events: auto;
}
.mine {
  position: absolute;
  outline: 2px solid var(--iris);
  pointer-events: none;
}
.obj.veiled {
  opacity: 0.3;
}
.way:empty {
  display: none;
}
.way {
  position: absolute;
  top: 8px;
  left: 12px;
  margin: 0;
  padding: 2px 10px;
  border-radius: 6px;
  background: var(--paper);
  border: 1px solid var(--iris);
  font-size: 0.85em;
}
.listed {
  position: absolute;
  z-index: 4;
  border: 2px dashed var(--iris); /* 5.9:1 on white (1.4.11) */
  pointer-events: none;
}
.pin {
  position: absolute;
  z-index: 5;
  transform: translate(-6px, calc(-100% - 4px));
  display: inline-flex;
  align-items: center;
  gap: 3px;
  height: 20px;
  min-width: 20px;
  padding: 0 5px;
  border: 1px solid var(--iris);
  border-radius: 999px;
  background: var(--paper);
  color: var(--iris);
  font: 600 11px var(--font-ui);
  white-space: nowrap;
}
.ghost {
  position: absolute;
  z-index: 4;
  border: 1.5px dashed var(--iris);
  background: color-mix(in srgb, var(--iris) 6%, transparent);
  pointer-events: none;
}
.content-area {
  position: absolute;
  z-index: 3;
  outline: 1px dashed var(--iris);
  pointer-events: none;
}
.ghost-line {
  position: absolute;
  z-index: 4;
  pointer-events: none;
}
.ghost-line.across {
  left: 0;
  right: 0;
  border-top: 1px dashed var(--iris);
}
.ghost-line.down {
  top: 0;
  bottom: 0;
  border-left: 1px dashed var(--iris);
}
.pin.anchor {
  background: var(--iris);
  color: var(--paper); /* on --iris, 5.9:1 (1.4.3) */
}
.name-chip {
  position: absolute;
  z-index: 5;
  transform: translateY(calc(-100% - 6px));
  max-width: 240px;
  padding: 2px 8px;
  border-radius: 6px;
  background: var(--iris);
  color: var(--paper); /* on --iris, 5.9:1 (1.4.3) */
  font: 600 12px var(--font-ui);
  white-space: nowrap;
}
.listed.forming {
  border: 2px dotted var(--iris);
}
.drawn {
  position: absolute;
  outline: 1px dashed var(--iris);
  background: color-mix(in srgb, var(--iris) 8%, transparent);
  pointer-events: none;
}
.sr {
  position: absolute;
  width: 1px;
  height: 1px;
  margin: -1px;
  overflow: hidden;
  clip-path: inset(50%);
  white-space: nowrap;
}
</style>
