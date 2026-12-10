<script setup lang="ts">
// The chart panel (E6.33, D1865): a floating panel beside the sheet, which stays editable. Insert ▸ Chart… opens it on a
// new chart, "Chart…" in a chart's context menu on that chart (D1876). The preview at its top is the figure the server
// gives of the draft (`preview_figure`, D1863), so the chart is the one that was seen. The kinds, channels, options and
// axes come from the catalogue (`chart_kinds`, D1860), and what the source's columns are, how the channels were filled
// and what there is to say of it come with the preview: there is no code for a single kind here.
//
// A new chart is shown as one choice (E6.31, D1475): a slide of its own right after the tab shown (the default), or, on
// a sheet, a floating object on it, and on a slide, on that slide. A slide has no cells to select, so there the chart
// reads a table or a query result.
//
// A chart that is changed stays as it is until Update. Somebody else's change of it is never overwritten unasked: the
// panel compares the definition it knows (`known`) with the one in the document, and Update says which one it knows.
// Inserted and deleted rows and columns are no such change: the draft and `known` follow them (`lib/chart-moves.ts`).
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue'
import { movedDraft, type CellsOfName, type StructuralEdit } from '~/lib/chart-moves'
import { rangeLabel } from '~/lib/cells'
import { byPurpose, chartPreview, draftFrom, draftOf, fitToKind, formOf, sameDraft, shapeOf, sourceGone, sourceOf, type PanelForm, type PanelSource, type PreviewShown } from '~/lib/chart-panel'
import type { ChannelInfo, ChartDraft, ChartFigures, ChartKind, ChartReading, Pointer } from '~/lib/charts'
import { nameAt, referLabel, visibleNames, type NameInfo } from '~/lib/names'
import type { ChartShownAs, Session } from '~/lib/session'
import { useDraggable } from '~/lib/use-draggable'
import { useI18n } from '~/lib/i18n'

const { t } = useI18n()

const props = defineProps<{
  session: Session
  /** the sheet shown, or the one last shown while a slide is */
  sheet: string
  /** the slide shown, or `''` while a sheet is */
  slide: string
  /** the selection as it is now: the source at opening, and what "Use selection" takes */
  range: { r0: number; c0: number; r1: number; c1: number }
  readonly: boolean
  /** beside another panel, which has the place at the right */
  beside: boolean
  /** the chart that is changed, as the object that shows it and its definition; `null` for a new one */
  change: { object: string; chart: string } | null
  /** Where the floating object lands — the current selection's top-left cell, at a fixed default size (there is
   * no aspect to keep, unlike an image's `anchorFor`). */
  anchorFor: () => { row: number; col: number; w: number; h: number }
}>()
const emit = defineEmits<{ close: []; inserted: [made: { object: string; slide: string | null }, showAs: ChartShownAs]; updated: [] }>()

const root = ref<HTMLElement | null>(null)
const firstField = ref<HTMLSelectElement | null>(null)
const { offset, moving, start: startMove, key: moveKey, refit } = useDraggable(root, 'chart-panel')

// ---------------------------------------------------------------------------------------------------------- the draft
const onSlide = computed(() => props.slide !== '')
const state = props.session.state
const tables = computed(() => (onSlide.value || props.change ? state.names : visibleNames(state.names, props.sheet)).filter((n) => n.header && n.region !== null))
const selected = (): PanelSource => ({ kind: 'cells', sheet: props.sheet, ...props.range })
const named = (n: NameInfo): PanelSource => ({ kind: 'name', id: n.id, name: n.name })

/** The definition of the chart that is changed as it is in the document now; `null` for a new one, or one that is gone. */
const inDocument = computed<ChartDraft | null>(() => {
  const spec = props.change && state.objects[props.change.object] ? state.charts[props.change.chart] : null
  return spec ? draftFrom(spec) : null
})
const nameInDocument = () => (props.change ? (state.objects[props.change.object]?.name ?? '') : '')

/** What the panel opens on: the selection, as the table it is if it is exactly one; on a slide the first table. */
function firstSource(): PanelSource | null {
  if (onSlide.value) return tables.value[0] ? named(tables.value[0]) : null
  const at = nameAt(state.names, props.sheet, props.range.r0, props.range.c0, props.range.r1, props.range.c1)
  return at?.header ? named(at) : selected()
}
const form = reactive<PanelForm>(
  inDocument.value
    ? formOf(inDocument.value, state.names)
    : { source: firstSource(), chartKind: '', seriesIn: 'columns', headerRow: true, title: '', legend: true, channels: {}, options: {}, axisTitles: {}, untitled: {} },
)
const name = ref(nameInDocument())
const placement = ref<ChartShownAs>('slide')
watch(onSlide, (slide) => {
  if (placement.value === (slide ? 'sheet' : 'on_slide')) placement.value = 'slide'
})

const kinds = ref<ChartKind[]>([])
const kind = computed(() => kinds.value.find((k) => k.id === form.chartKind) ?? null)
/** The kinds in one row, those of one purpose side by side (the catalogue's order is the purposes', D1860). */
const ordered = computed(() => byPurpose(kinds.value).flatMap((group) => group.kinds))
function chooseKind(id: string) {
  const before = kind.value
  form.chartKind = id
  if (kind.value) Object.assign(form, fitToKind(form, kind.value, before))
}
/** An option as the chart has it: an automatic one as its rule says for what is drawn (D1925). */
const optionOn = (id: string) => Boolean(form.options[id] ?? reading.value?.options[id] ?? false)
/** A number option as typed: empty while the kind works it out (a histogram's bin width, D1940). */
const numberOf = (id: string) => (typeof form.options[id] === 'number' ? form.options[id] : '')
/** A number typed into an option: a positive one, else automatic again. */
function setNumber(id: string, text: string) {
  const number = Number(text)
  form.options[id] = text.trim() !== '' && Number.isFinite(number) && number > 0 ? number : null
}

// --------------------------------------------------------------------------------------------------------- the source
const cells = ref<Extract<PanelSource, { kind: 'cells' }> | null>(form.source?.kind === 'cells' ? form.source : null)
const keyOf = (s: PanelSource) => (s.kind === 'name' ? `name:${s.id}` : s.kind)
const gone = computed(() => sourceGone(form.source, state.sheets, state.names))
const sheetName = (id: string) => state.sheets.find((s) => s.id === id)?.name ?? ''
const cellsLabel = computed(() => (cells.value ? t('Cells {range}', { range: `${sheetName(cells.value.sheet)}!${rangeLabel(cells.value.r0, cells.value.c0, cells.value.r1, cells.value.c1)}` }) : ''))
/** The names to choose from, with the chosen one even when it is gone, so that the field says what it was. */
const choices = computed(() => {
  const list = tables.value.map((n) => ({ key: keyOf(named(n)), label: `${n.name} (${referLabel(n)})`, source: named(n) }))
  const s = form.source
  if (s?.kind === 'name' && s.name && !list.some((c) => c.key === keyOf(s))) list.unshift({ key: keyOf(s), label: s.name, source: s })
  return list
})
const chosen = computed({
  get: () => (form.source && (form.source.kind !== 'name' || form.source.name) && form.source.kind !== 'gone' ? keyOf(form.source) : ''),
  set: (key: string) => choose(key === 'cells' ? cells.value : (choices.value.find((c) => c.key === key)?.source ?? null)),
})
/** Another source: the channels pointed into the one before. */
function choose(source: PanelSource | null) {
  form.source = source
  form.channels = {}
}
function useSelection() {
  touched.value = true
  cells.value = selected() as Extract<PanelSource, { kind: 'cells' }>
  choose(cells.value)
}
const shape = computed(() => shapeOf(form.source, state.names))
const isName = computed(() => form.source?.kind === 'name')
const manyRows = computed(() => isName.value || shape.value.rows > 1)
const manyCols = computed(() => shape.value.cols > 1)
function chooseDirection(way: 'columns' | 'rows') {
  form.seriesIn = way
  form.channels = {}
}

/** Rows and columns were inserted or deleted: what the draft reads follows, and what is known of the chart. */
function follow(edit: StructuralEdit) {
  const region: CellsOfName = (id) => state.names.find((n) => n.id === id)?.region ?? null
  if (known.value) known.value = movedDraft(known.value, edit, region)
  const now = draftOf(form, kind.value)
  if (now && kind.value) {
    const { source, channels } = movedDraft(now, edit, region).subplots[0]!
    form.source = sourceOf(source, state.names)
    form.channels = channels
  }
  const kept = cells.value
  if (form.source?.kind === 'cells') cells.value = form.source
  else if (kept?.sheet === edit.sheet) cells.value = null
}

// -------------------------------------------------------------------------------------------------------- the preview
const shown = ref<PreviewShown>({ what: 'nothing' })
const reading = ref<ChartReading | null>(null)
const preview = chartPreview(
  (draft) => props.session.previewFigure(draft),
  (what) => {
    shown.value = what
    if (what.what === 'figure') reading.value = what.reading
  },
)
const draft = computed(() => (gone.value ? null : draftOf(form, kind.value)))
const figures: ChartFigures = {
  figureOf: () => ('figure' in shown.value ? shown.value.figure : null),
  ensureFigure: async () => {},
}
const goneText = computed(() => {
  const s = form.source
  if (s?.kind === 'gone') return t('The cells of this chart were deleted. Choose another source.')
  if (s?.kind !== 'name') return t('The sheet of these cells is gone. Choose another source.')
  return s.name ? t('“{name}” is gone. Choose another source.', { name: s.name }) : t('The table or query result of this chart is gone. Choose another source.')
})
let asked = false
watch(
  [() => JSON.stringify(draft.value), gone, kind, () => state.contentChanges, () => state.names],
  () => {
    if (gone.value) {
      reading.value = null
      return preview.say({ what: 'problem', text: goneText.value })
    }
    if (!kind.value) return preview.say({ what: 'nothing' })
    if (!draft.value) return preview.say({ what: 'sample', figure: kind.value.sample })
    preview.of(draft.value, !asked)
    asked = true
  },
  { immediate: true },
)
// The preview is as wide as the panel leaves it: a narrow window's panel is as wide as the window.
const frame = ref<HTMLElement | null>(null)
const previewWidth = ref(366)
const previewHeight = 190
const sized = new ResizeObserver(([entry]) => {
  if (entry && entry.contentRect.width > 0) previewWidth.value = Math.round(entry.contentRect.width)
})
const problems = computed(() => (shown.value.what === 'figure' ? shown.value.reading.problems : []))
const blocking = computed(() => problems.value.filter((p) => p.blocks))
/** What a screen reader hears of the preview: why it is empty, or that it is one. */
const previewLabel = computed(() => [t('Preview of the chart'), ...blocking.value.map((p) => p.text)].join('. '))

// ------------------------------------------------------------------------------------------------------- the channels
const SPLIT = 'split'
const columns = computed(() => reading.value?.columns ?? [])
const keyOfPointer = (pointer: Pointer | null) => JSON.stringify(pointer)
const bound = (channel: string) => (reading.value?.channels[channel] ?? []).map((i) => columns.value[i]!.name)
const isAutomatic = (channel: string) => !form.channels[channel]
/** The columns a channel offers: those of a type it takes, and the ones it has. */
function offered(channel: ChannelInfo) {
  const has = new Set((form.channels[channel.id] ?? []).map(keyOfPointer))
  return columns.value.flatMap((column) => {
    if (column.pointer === null) return []
    const key = keyOfPointer(column.pointer)
    return channel.accepts.includes(column.type) || has.has(key) ? [{ key, pointer: column.pointer, name: column.name }] : []
  })
}
/** The column a channel points to that is not there (any more), so that the field can say so. */
const lost = (channel: ChannelInfo) => (form.channels[channel.id] ?? []).some((pointer) => !offered(channel).some((c) => c.key === keyOfPointer(pointer)))
function automaticLabel(channel: string): string {
  const names = isAutomatic(channel) ? bound(channel) : []
  return names.length ? t('Automatic ({columns})', { columns: names.join(', ') }) : t('Automatic')
}
const chosenOne = (channel: ChannelInfo) => {
  const pointers = form.channels[channel.id]
  if (!pointers) return ''
  return lost(channel) ? 'lost' : keyOfPointer(pointers[0]!)
}
function chooseOne(channel: ChannelInfo, key: string) {
  if (key === '') return void delete form.channels[channel.id]
  form.channels[channel.id] = [JSON.parse(key) as Pointer]
}
const split = computed(() => SPLIT in form.channels)
const isTicked = (channel: ChannelInfo, pointer: Pointer) => (form.channels[channel.id] ?? []).some((p) => p === pointer)
/** Ticking a column ends automatic, and unticking the last one returns to it; while the chart is split there is one. */
function tick(channel: ChannelInfo, pointer: Pointer, on: boolean) {
  const others = (form.channels[channel.id] ?? []).filter((p) => p !== pointer)
  const next = on ? [...(split.value ? [] : others), pointer] : others
  if (next.length) form.channels[channel.id] = next
  else delete form.channels[channel.id]
}
function setAutomatic(channel: ChannelInfo) {
  delete form.channels[channel.id]
}
function manyLabel(channel: ChannelInfo): string {
  if (isAutomatic(channel.id)) return automaticLabel(channel.id)
  return bound(channel.id).join(', ') || t('No column')
}
const open = ref('') // the channel of many columns whose list is open
/** Close the list, with the focus back at the field it is of (it may have been in the list). */
function closeList() {
  root.value?.querySelector<HTMLElement>(`[data-testid=chart-channel-${open.value}]`)?.focus()
  open.value = ''
}
const many = computed(() => kind.value?.channels.find((c) => c.many) ?? null)
/** Why "Split by" cannot be chosen: it needs exactly one column of values. */
const noSplit = computed(() => {
  const channel = many.value
  const splits = kind.value?.channels.some((c) => c.id === SPLIT) ?? false // (a pie and a heatmap are not split, D1944)
  if (!channel || !splits || split.value || !reading.value || reading.value.channels[channel.id]?.length === 1) return ''
  return t('Splitting needs one column for {channel}', { channel: channel.name })
})
const leftOut = computed(() => (reading.value?.left_out ?? []).map((i) => columns.value[i]!.name).join(', '))
const sameNamed = computed(() => columns.value.some((column) => column.pointer === null))

// -------------------------------------------------------------------------------------------- changing a chart (D1876)
/** The definition and the name of the chart as the one who changes it knows them. */
const known = ref<ChartDraft | null>(inDocument.value)
const knownName = ref(name.value)
/** Somebody changed the chart meanwhile: who, when it is known, `null` while nobody did. */
const conflict = ref<{ who: string } | null>(null)
const deleted = computed(() => props.change !== null && inDocument.value === null)
const typedName = computed(() => name.value.trim())
/** Only what a person does counts as a change. */
const touched = ref(false)
const changed = computed(() => (props.change ? !sameDraft(draftOf(form, kind.value) ?? known.value, known.value) || typedName.value !== knownName.value : touched.value))

function loadTheirs() {
  if (!inDocument.value) return
  Object.assign(form, formOf(inDocument.value, state.names))
  if (form.source?.kind === 'cells') cells.value = form.source
  known.value = inDocument.value
  conflict.value = null
}
function keepMine() {
  known.value = inDocument.value
  conflict.value = null
}
function heardOfAChange(now: ChartDraft | null) {
  if (!now) return // (it was deleted: it may come back)
  if (sameDraft(now, known.value)) conflict.value = null
  else if (changed.value) conflict.value ??= { who: '' }
  else loadTheirs()
}
watch(() => (props.change ? state.charts[props.change.chart] : null), () => heardOfAChange(inDocument.value))
// The step that changed it comes right after the change itself.
watch(
  () => state.entries.length,
  () => {
    if (conflict.value && !conflict.value.who) conflict.value.who = state.entries.at(-1)?.author ?? ''
  },
)
watch(nameInDocument, (now) => {
  if (typedName.value === knownName.value) name.value = now
  knownName.value = now
})
const conflictText = computed(() => {
  const who = conflict.value?.who
  if (!who || who === state.me.user) return t('This chart was changed.')
  return who.toLowerCase() === 'ai' ? t('The ai changed this chart.') : t('{name} changed this chart.', { name: who })
})

// ------------------------------------------------------------------------------------------------ inserting, updating
const busy = ref(false)
/** A chart that is there may be changed while what it reads stays as it is, even with nothing to draw. */
const drawable = computed(() => {
  const now = draft.value?.subplots[0]
  if (!now || shown.value.what === 'problem') return false
  if (!blocking.value.length) return true
  const before = known.value?.subplots[0]
  return before !== undefined && JSON.stringify([now.source, now.kind, now.channels]) === JSON.stringify([before.source, before.kind, before.channels])
})
const can = computed(() => drawable.value && !props.readonly && !busy.value && (!props.change || (changed.value && !conflict.value && !deleted.value)))

async function submit() {
  if (!can.value || !draft.value) return
  busy.value = true
  if (props.change) await update(props.change.chart, draft.value)
  else {
    const made = await props.session.insertChart(draft.value, placement.value, typedName.value, placement.value === 'sheet' ? props.anchorFor() : undefined)
    if (made) emit('inserted', made, placement.value)
  }
  busy.value = false
}
async function update(chart: string, mine: ChartDraft) {
  const newName = typedName.value && typedName.value !== knownName.value ? typedName.value : undefined
  let done = await props.session.updateChart(chart, mine, known.value!, newName)
  // Rows that were inserted as it was sent are no change by anybody: what is known has followed them by now.
  if (done === 'changed' && draft.value && sameDraft(inDocument.value, known.value)) done = await props.session.updateChart(chart, draft.value, known.value!, newName)
  if (done === true) emit('updated')
  else if (done === 'changed' && inDocument.value) conflict.value ??= { who: '' }
}

function onKey(event: KeyboardEvent) {
  moveKey(event)
  if (event.key === 'Escape') {
    event.preventDefault()
    if (open.value) closeList()
    else emit('close')
  }
  event.stopPropagation() // the sheet's keys are the sheet's
}

/** Why the panel stays with the chart it has (one panel, D1876): said when another is asked for. */
const stays = ref(false)
watch(changed, () => (stays.value = false))

onMounted(async () => {
  if (frame.value) sized.observe(frame.value)
  props.session.onStructure.add(follow)
  void nextTick(() => {
    refit()
    firstField.value?.focus()
  })
  const [free, all] = await Promise.all([props.change ? null : props.session.freeName('chart'), props.session.chartKinds()])
  if (!name.value && !props.change) name.value = free ?? t('Chart')
  kinds.value = all
  const first = form.chartKind || all[0]?.id
  if (first) chooseKind(first)
})
onBeforeUnmount(() => {
  props.session.onStructure.delete(follow)
  preview.stop()
  sized.disconnect()
})

defineExpose({
  /** whether the person changed anything: then another panel, or the panel of another chart, leaves this one open */
  isChanged: () => changed.value,
  focus: () => firstField.value?.focus(),
  /** another chart was asked for: say why this one stays */
  stay: () => {
    stays.value = true
    firstField.value?.focus()
  },
})
</script>

<template>
  <aside ref="root" class="chart-panel" :class="{ moving, beside }" role="region" :aria-label="change ? t('Change chart') : t('Insert chart')" :style="{ '--dx': `${offset.x}px`, '--dy': `${offset.y}px` }" data-testid="chart-panel" @keydown="onKey">
    <header @pointerdown="startMove">
      <svg class="grip" viewBox="0 0 10 16" width="10" height="16" aria-hidden="true"><circle cx="2.5" cy="3" r="1.4" /><circle cx="7.5" cy="3" r="1.4" /><circle cx="2.5" cy="8" r="1.4" /><circle cx="7.5" cy="8" r="1.4" /><circle cx="2.5" cy="13" r="1.4" /><circle cx="7.5" cy="13" r="1.4" /></svg>
      <h2>{{ change ? t('Change chart') : t('Insert chart') }}</h2>
      <button type="button" class="icon" :aria-label="t('Close')" @click="emit('close')">✕</button>
    </header>

    <form class="form" @submit.prevent="submit" @input="touched = true">
      <div v-if="stays || deleted || conflict" class="notices">
        <div v-if="stays" class="said" role="alert">{{ change ? t('Update or cancel this change first.') : t('Insert or cancel this chart first.') }}</div>
        <div v-if="deleted" class="said" role="alert" data-testid="chart-deleted">{{ t('This chart was deleted.') }}</div>
        <div v-else-if="conflict" class="said" role="alert" data-testid="chart-conflict">
          {{ conflictText }}
          <span class="buttons">
            <button type="button" class="btn" @click="loadTheirs">{{ t('Load theirs') }}</button>
            <button type="button" class="btn" @click="keepMine">{{ t('Keep mine') }}</button>
          </span>
        </div>
      </div>
      <div class="body">
        <div ref="frame" class="preview" role="img" :aria-label="previewLabel" data-testid="chart-preview" :data-shows="shown.what">
          <ChartView v-if="'figure' in shown" :session="figures" chart-id="draft" :width="previewWidth" :height="previewHeight" />
          <span v-if="shown.what === 'sample'" class="badge">{{ t('Sample data') }}</span>
        </div>
        <p v-if="shown.what === 'problem'" class="problem" role="alert">{{ shown.text }}</p>
        <template v-for="problem in problems" :key="problem.text">
          <p :class="problem.blocks ? 'sr-only' : 'said'" role="status" data-testid="chart-problem">{{ problem.text }}.</p>
          <p v-if="problem.hint" class="said">{{ problem.hint }}.</p>
        </template>

        <div class="with-button">
          <label class="field grow">
            {{ t('Source') }}
            <select ref="firstField" v-model="chosen" data-testid="chart-source">
              <option v-if="!chosen" value="" disabled>{{ t('Choose a source') }}</option>
              <option v-if="cells" value="cells">{{ cellsLabel }}</option>
              <option v-for="c in choices" :key="c.key" :value="c.key">{{ c.label }}</option>
            </select>
          </label>
          <button type="button" class="btn" :disabled="onSlide" @click="useSelection">{{ t('Use selection') }}</button>
        </div>
        <p v-if="onSlide && !choices.length" class="hint" role="alert">{{ t('This workbook has no table or query result yet: select the cells on a sheet first.') }}</p>
        <fieldset class="inline" :disabled="!manyRows || !manyCols">
          <legend>{{ t('Series are in') }}</legend>
          <label class="radio"><input type="radio" name="series-in" value="columns" :checked="form.seriesIn === 'columns'" @change="chooseDirection('columns')" >{{ t('Columns') }}</label>
          <label class="radio"><input type="radio" name="series-in" value="rows" :checked="form.seriesIn === 'rows'" @change="chooseDirection('rows')" >{{ t('Rows') }}</label>
        </fieldset>
        <label class="check"><input v-model="form.headerRow" type="checkbox" :disabled="!manyRows || isName" >{{ t('First row is a header') }}</label>

        <fieldset class="kinds sep" data-testid="chart-kinds">
          <legend class="sr-only">{{ t('Kind of chart') }}</legend>
          <label v-for="k in ordered" :key="k.id" class="kind" :class="{ on: k.id === form.chartKind }" :data-kind="k.id">
            <input class="sr-only" type="radio" name="chart-kind" :value="k.id" :checked="k.id === form.chartKind" :aria-label="k.name" :aria-describedby="`chart-kind-tip-${k.id}`" @change="chooseKind(k.id)" >
            <ChartKindIcon :kind="k.id" />
            <span :id="`chart-kind-tip-${k.id}`" class="tip" role="tooltip">{{ k.name }} · {{ k.purpose }}</span>
          </label>
          <p class="chosen" data-testid="chart-kind-chosen" aria-hidden="true"><template v-if="kind"><b>{{ kind.name }}</b> · {{ kind.purpose }}</template></p>
        </fieldset>

        <div v-if="kind" class="two sep">
          <template v-for="channel in kind.channels" :key="channel.id">
            <div v-if="channel.many" class="field">
              <span :id="`chart-${channel.id}`">{{ channel.name }}</span>
              <button type="button" class="list" :aria-labelledby="`chart-${channel.id} chart-${channel.id}-now`" :aria-expanded="open === channel.id" :data-testid="`chart-channel-${channel.id}`" :disabled="!reading" @click="open = open === channel.id ? '' : channel.id">
                <span :id="`chart-${channel.id}-now`">{{ manyLabel(channel) }}</span><svg viewBox="0 0 10 6" width="10" height="6" aria-hidden="true"><path d="M1 1l4 4 4-4" fill="none" stroke="currentColor" stroke-width="1.6" /></svg>
              </button>
            </div>
            <label v-else class="field">
              {{ channel.name }}
              <select :value="chosenOne(channel)" :disabled="!reading || (channel.id === SPLIT && noSplit !== '')" :aria-describedby="channel.id === SPLIT && noSplit ? 'chart-no-split' : undefined" :data-testid="`chart-channel-${channel.id}`" @change="chooseOne(channel, ($event.target as HTMLSelectElement).value)">
                <option value="">{{ channel.id === SPLIT ? t('None') : automaticLabel(channel.id) }}</option>
                <option v-if="lost(channel)" value="lost" disabled>{{ t('No column') }}</option>
                <option v-for="column in offered(channel)" :key="column.key" :value="column.key">{{ column.name }}</option>
              </select>
            </label>
            <fieldset v-if="open === channel.id" class="columns" :data-testid="`chart-columns-${channel.id}`">
              <legend class="sr-only">{{ channel.name }}</legend>
              <label class="check"><input type="checkbox" :checked="isAutomatic(channel.id)" @change="setAutomatic(channel)" >{{ t('Automatic') }}</label>
              <label v-for="column in offered(channel)" :key="column.key" class="check">
                <input :type="split ? 'radio' : 'checkbox'" :name="split ? `chart-one-${channel.id}` : undefined" :checked="isTicked(channel, column.pointer)" @change="tick(channel, column.pointer, ($event.target as HTMLInputElement).checked)" >{{ column.name }}
              </label>
              <p v-if="split" class="hint">{{ t('One column only, while the chart is split') }}</p>
            </fieldset>
          </template>
        </div>
        <p v-if="noSplit" id="chart-no-split" class="hint">{{ noSplit }}</p>
        <p v-if="leftOut" class="hint" data-testid="chart-left-out">{{ t('Not in the chart: {columns}', { columns: leftOut }) }}</p>
        <p v-if="sameNamed" class="hint" data-testid="chart-same-named">{{ t('Two columns of the result have the same name. Write AS in the query to tell them apart.') }}</p>
        <div v-if="kind" class="two">
          <template v-for="option in kind.options" :key="option.id">
            <label v-if="option.type === 'number'" class="field">{{ option.name }}<input type="number" min="0" step="any" :placeholder="t('Automatic')" :value="numberOf(option.id)" :data-testid="`chart-option-${option.id}`" @change="setNumber(option.id, ($event.target as HTMLInputElement).value)" ></label>
            <label v-else-if="option.type === 'choice'" class="field">{{ option.name }}<select :value="form.options[option.id] ?? option.default" :data-testid="`chart-option-${option.id}`" @change="form.options[option.id] = ($event.target as HTMLSelectElement).value"><option v-for="choice in option.choices" :key="choice.id" :value="choice.id">{{ choice.name }}</option></select></label>
            <label v-else class="check"><input type="checkbox" :checked="optionOn(option.id)" :data-testid="`chart-option-${option.id}`" @change="form.options[option.id] = ($event.target as HTMLInputElement).checked" >{{ option.name }}</label>
          </template>
          <label class="check"><input v-model="form.legend" type="checkbox" >{{ t('Legend') }}</label>
        </div>

        <label class="field sep">{{ t('Title (optional)') }}<input v-model="form.title" autocomplete="off" maxlength="120" ></label>
        <div v-if="kind" class="two">
          <div v-for="axis in kind.axes" :key="axis.id" class="field">
            <label class="check"><input type="checkbox" :checked="!form.untitled[axis.id]" @change="form.untitled[axis.id] = !($event.target as HTMLInputElement).checked" >{{ t('{axis} title', { axis: axis.name }) }}</label>
            <input v-model="form.axisTitles[axis.id]" autocomplete="off" maxlength="120" :aria-label="t('{axis} title', { axis: axis.name })" :disabled="form.untitled[axis.id]" :placeholder="form.untitled[axis.id] ? '' : reading?.axis_titles[axis.id]" :data-testid="`chart-title-${axis.id}`" >
          </div>
        </div>

        <fieldset v-if="!change" class="show-as sep">
          <legend>{{ t('Show as') }}</legend>
          <label class="radio"><input v-model="placement" type="radio" value="slide" >{{ t('A slide') }}</label>
          <label v-if="onSlide" class="radio"><input v-model="placement" type="radio" value="on_slide" >{{ t('On this slide') }}</label>
          <label v-else class="radio"><input v-model="placement" type="radio" value="sheet" >{{ t('A floating object on the sheet') }}</label>
        </fieldset>
        <label class="field" :class="{ sep: change }">{{ t('Name of the chart') }}<input v-model="name" autocomplete="off" maxlength="60" ></label>
      </div>
      <footer>
        <button class="btn" type="button" @click="emit('close')">{{ t('Cancel') }}</button>
        <button class="btn primary" type="submit" :disabled="!can">{{ change ? (busy ? t('Updating…') : t('Update')) : busy ? t('Inserting…') : t('Insert') }}</button>
      </footer>
    </form>
  </aside>
</template>

<style scoped>
/* The place and the way to move it are Search & Replace's (D282, D520). */
.chart-panel {
  position: fixed;
  z-index: 40;
  top: calc(140px + var(--dy, 0px));
  right: calc(16px + var(--dock-width, 0px) - var(--dx, 0px));
  bottom: calc(56px - var(--dy, 0px));
  width: 404px;
  max-width: calc(100vw - 32px);
  display: flex;
  flex-direction: column;
  background: var(--surface);
  color: var(--text);
  border: 1px solid var(--line);
  border-radius: var(--radius-floating);
  box-shadow: var(--shadow);
  font-size: 13px;
  overflow: hidden;
}
.chart-panel.beside {
  right: calc(412px + var(--dock-width, 0px) - var(--dx, 0px));
}
header {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 10px 12px 8px 14px;
  border-bottom: 1px solid var(--line);
  cursor: grab;
  touch-action: none;
  user-select: none;
}
.moving header {
  cursor: grabbing;
}
header .icon {
  cursor: pointer;
}
.grip {
  flex: none;
  margin-right: 6px;
  fill: var(--muted);
}
header h2 {
  flex: 1;
  margin: 0;
  font-size: 15px;
  font-weight: 600;
}
.icon {
  border: 0;
  background: none;
  color: var(--muted);
  font-size: 14px;
  line-height: 1;
  padding: 6px;
  border-radius: 6px;
  cursor: pointer;
}
.form {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-height: 0;
}
.notices {
  display: grid;
  gap: 10px;
  padding: 12px 17px 0;
}
.body {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 12px 17px;
  display: grid;
  gap: 10px;
  align-content: start;
}
.preview {
  position: relative;
  height: 192px;
  overflow: hidden;
  border: 1px solid var(--line);
  border-radius: 8px;

}
.badge {
  position: absolute;
  top: 8px;
  left: 8px;
  padding: 2px 8px;
  border-radius: 999px;
  background: var(--surface);
  color: var(--text);
  border: 1px solid var(--line);
  font-size: 11px;
}
.problem,
.hint {
  margin: 0;
}
.hint {
  color: var(--muted);
}
.problem {
  font-weight: 500;
}
.said {
  margin: 0;
  padding: 8px 10px;
  border: 1px solid var(--apricot);
  border-radius: 8px;
  background: color-mix(in srgb, var(--apricot) 14%, var(--surface));
}
.buttons {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 8px;
}
.list {
  width: 100%;
  padding: 8px 10px;
  font-size: 14px;
  color: var(--text);
  background: var(--surface);
  border: 1px solid var(--line-field);
  border-radius: 8px;
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 6px;
  text-align: start;
}
.list span {
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.list svg {
  flex: none;
}
.field .check input {
  width: auto;
}
.columns {
  grid-column: 1 / -1;
  display: grid;
  gap: 6px;
  padding: 8px 10px;
  border: 1px solid var(--line-field);
  border-radius: 8px;
}
.with-button {
  display: flex;
  align-items: end;
  gap: 8px;
}
.grow {
  flex: 1;
  min-width: 0;
}
.field {
  display: grid;
  gap: 4px;
  min-width: 0;
}
.field select,
.field input {
  width: 100%;
  min-width: 0;
}
.two {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 10px;
}
.sep {
  border-top: 1px solid var(--line);
  padding-top: 10px;
}
fieldset {
  margin: 0;
  padding: 0;
  border: none;
  display: flex;
  flex-wrap: wrap;
  gap: 6px 14px;
}
fieldset.sep {
  border-top: 1px solid var(--line);
}
legend {
  padding: 0;
  margin-bottom: 4px;
  color: var(--muted);
}
fieldset.sep legend {
  float: left;
  width: 100%;
}
.radio,
.check {
  display: flex;
  align-items: center;
  gap: 6px;
  font-weight: normal;
}
fieldset.kinds {
  gap: 4px;
  padding-top: 10px;
}
/* (one icon a kind: its name and what it is for in a tooltip on hover and focus, and under the row for the chosen one) */
.kind {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  width: 34px;
  height: 30px;
  border: 1px solid var(--line-field);
  border-radius: 6px;
  color: var(--muted);
  cursor: pointer;
}
.kind:hover {
  color: var(--text);
}
.kind.on {
  color: var(--app);
  border-color: var(--app);
  box-shadow: 0 0 0 1px var(--app);
}
.kind:has(input:focus-visible) {
  outline: 2px solid var(--app);
  outline-offset: 2px;
}
.kind .tip {
  position: absolute;
  bottom: calc(100% + 6px);
  left: 50%;
  transform: translateX(-50%);
  z-index: 2;
  padding: 4px 8px;
  border: 1px solid var(--line);
  border-radius: 6px;
  background: var(--surface);
  color: var(--text);
  font-size: 12px;
  white-space: nowrap;
  pointer-events: none;
  visibility: hidden;
}
/* (on hover, and when the keyboard is on it; one at a time: the one under the pointer wins) */
.kind:hover .tip,
.kind:has(input:focus-visible) .tip {
  visibility: visible;
}
.kinds:hover .kind:not(:hover) .tip {
  visibility: hidden;
}
.chosen {
  flex-basis: 100%;
  margin: 2px 0 0;
  font-size: 12px;
  color: var(--muted);
}
.chosen b {
  color: var(--text);
  font-weight: 500;
}
footer {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
  padding: 10px 17px;
  border-top: 1px solid var(--line);
}
@media (max-width: 720px) {
  .chart-panel,
  .chart-panel.beside {
    top: auto;
    left: calc(8px + var(--dx, 0px));
    right: calc(8px - var(--dx, 0px));
    bottom: calc(8px - var(--dy, 0px));
    width: auto;
    max-width: none;
    max-height: 70vh;
  }
}
</style>
