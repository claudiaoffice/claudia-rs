<script setup lang="ts">
// Insert ▸ Chart… (E6.33, D1865): a floating panel beside the sheet, which stays editable. The preview at its top is the
// figure the server gives of the draft (`preview_figure`, D1863), so the inserted chart is the one that was seen. The
// kinds, channels, options and axes come from the catalogue (`chart_kinds`, D1860): there is no code for a single kind.
//
// "Show as" (E6.31, D1475) is one choice: a slide of its own right after the tab shown (the default), or, on a sheet,
// a floating object on it, and on a slide, on that slide. A slide has no cells to select, so there the chart reads a
// table or a query result. The name is the chart's, whatever it is shown as; it starts as the next free "Chart n".
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue'
import { rangeLabel, show } from '~/lib/cells'
import { byPurpose, chartPreview, draftOf, fitToKind, shapeOf, sourceGone, type PanelForm, type PanelSource, type PreviewShown } from '~/lib/chart-panel'
import type { ChartFigures, ChartKind } from '~/lib/charts'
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
  /** Where the floating object lands — the current selection's top-left cell, at a fixed default size (there is
   * no aspect to keep, unlike an image's `anchorFor`). */
  anchorFor: () => { row: number; col: number; w: number; h: number }
}>()
const emit = defineEmits<{ close: []; inserted: [made: { object: string; slide: string | null }, showAs: ChartShownAs] }>()

const root = ref<HTMLElement | null>(null)
const firstField = ref<HTMLSelectElement | null>(null)
const { offset, moving, start: startMove, key: moveKey, refit } = useDraggable(root, 'chart-panel')

// ---------------------------------------------------------------------------------------------------------- the draft
const onSlide = computed(() => props.slide !== '')
const state = props.session.state
const tables = computed(() => (onSlide.value ? state.names : visibleNames(state.names, props.sheet)).filter((n) => n.header && n.region !== null))
const selected = (): PanelSource => ({ kind: 'cells', sheet: props.sheet, ...props.range })
const named = (n: NameInfo): PanelSource => ({ kind: 'name', name: n.name, scope: n.scope })

/** What the panel opens on: the selection, as the table it is if it is exactly one; on a slide the first table. */
function firstSource(): PanelSource | null {
  if (onSlide.value) return tables.value[0] ? named(tables.value[0]) : null
  const at = nameAt(state.names, props.sheet, props.range.r0, props.range.c0, props.range.r1, props.range.c1)
  return at?.header ? named(at) : selected()
}
const form = reactive<PanelForm>({
  source: firstSource(),
  chartKind: '',
  seriesIn: 'columns',
  headerRow: true,
  title: '',
  legend: true,
  options: {},
  axisTitles: {},
})
const name = ref('')
const placement = ref<ChartShownAs>('slide')
watch(onSlide, (slide) => {
  if (placement.value === (slide ? 'sheet' : 'on_slide')) placement.value = 'slide'
})

// Only what a person does counts as a change: the titles a header row fills in do not (`changed`).
const changed = ref(false)

const kinds = ref<ChartKind[]>([])
const kind = computed(() => kinds.value.find((k) => k.id === form.chartKind) ?? null)
const purposes = computed(() => byPurpose(kinds.value))
function chooseKind(id: string) {
  form.chartKind = id
  if (kind.value) Object.assign(form, fitToKind(form, kind.value))
}

// --------------------------------------------------------------------------------------------------------- the source
const cells = ref<Extract<PanelSource, { kind: 'cells' }> | null>(form.source?.kind === 'cells' ? form.source : null)
const keyOf = (s: PanelSource) => (s.kind === 'cells' ? 'cells' : `name:${s.scope ?? ''}:${s.name}`)
const gone = computed(() => sourceGone(form.source, state.sheets, state.names))
const sheetName = (id: string) => state.sheets.find((s) => s.id === id)?.name ?? ''
const cellsLabel = computed(() => (cells.value ? t('Cells {range}', { range: `${sheetName(cells.value.sheet)}!${rangeLabel(cells.value.r0, cells.value.c0, cells.value.r1, cells.value.c1)}` }) : ''))
/** The names to choose from, with the chosen one even when it is gone, so that the field says what it was. */
const choices = computed(() => {
  const list = tables.value.map((n) => ({ key: keyOf(named(n)), label: `${n.name} (${referLabel(n)})`, source: named(n) }))
  const s = form.source
  if (s?.kind === 'name' && !list.some((c) => c.key === keyOf(s))) list.unshift({ key: keyOf(s), label: s.name, source: s })
  return list
})
const chosen = computed({
  get: () => (form.source ? keyOf(form.source) : ''),
  set: (key: string) => {
    form.source = key === 'cells' ? cells.value : (choices.value.find((c) => c.key === key)?.source ?? null)
    void autofillTitles(true)
  },
})
function useSelection() {
  changed.value = true
  cells.value = selected() as Extract<PanelSource, { kind: 'cells' }>
  form.source = cells.value
  void autofillTitles(true)
}
const shape = computed(() => shapeOf(form.source, state.names))
const isName = computed(() => form.source?.kind === 'name')
const manyRows = computed(() => isName.value || shape.value.rows > 1)
const manyCols = computed(() => shape.value.cols > 1)

/** "First row is a header" is meant to save typing: the two cells over the first column and the first data column read
 * like the axis titles a person would otherwise type, so they fill the first two axes — only where a field is blank, or
 * still says what was filled in for another source (`again`). */
let filled: Record<string, string> = {}
async function headings(): Promise<string[]> {
  const s = form.source
  if (!s) return []
  if (s.kind === 'name') return (tables.value.find((n) => keyOf(named(n)) === keyOf(s))?.columns ?? []).slice(0, 2).map((c) => c.name)
  if (!form.headerRow || s.r1 === s.r0) return []
  await props.session.ensure(s.sheet, s.r0, s.r0, s.c0, s.c1)
  return [s.c0, Math.min(s.c0 + 1, s.c1)].map((c) => show(props.session.cell(s.sheet, s.r0, c)))
}
async function autofillTitles(again = false) {
  const asked = form.source
  const words = await headings()
  if (asked !== form.source || !kind.value) return
  kind.value.axes.slice(0, 2).forEach(({ id }, i) => {
    if (again && form.axisTitles[id] === filled[id]) form.axisTitles[id] = ''
    if (!form.axisTitles[id]?.trim() && words[i]) form.axisTitles[id] = words[i]!
  })
  filled = { ...form.axisTitles }
}
watch(
  () => form.headerRow,
  (now) => {
    if (now) void autofillTitles()
  },
)

/** What "Automatic" means for a channel: the categories are the first column's, the values the others'. */
function automatic(index: number): string {
  const word = (index === 0 ? filled : {})[kind.value?.axes[index]?.id ?? '']
  return word ? t('Automatic ({column})', { column: word }) : t('Automatic')
}

// -------------------------------------------------------------------------------------------------------- the preview
const shown = ref<PreviewShown>({ what: 'nothing' })
const preview = chartPreview((draft) => props.session.previewFigure(draft), (what) => (shown.value = what))
const draft = computed(() => (gone.value ? null : draftOf(form, kind.value)))
const figures: ChartFigures = {
  figureOf: () => ('figure' in shown.value ? shown.value.figure : null),
  ensureFigure: async () => {},
}
const goneText = computed(() =>
  form.source?.kind === 'name' ? t('“{name}” is gone. Choose another source.', { name: form.source.name }) : t('The sheet of these cells is gone. Choose another source.'),
)
let asked = false
watch(
  [() => JSON.stringify(draft.value), gone, kind, () => state.contentChanges, () => state.names],
  () => {
    if (gone.value) return preview.say({ what: 'problem', text: goneText.value })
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

// ---------------------------------------------------------------------------------------------------------- inserting
const busy = ref(false)
const canInsert = computed(() => draft.value !== null && shown.value.what !== 'problem' && !props.readonly && !busy.value)

async function submit() {
  if (!canInsert.value || !draft.value) return
  busy.value = true
  const made = await props.session.insertChart(draft.value, placement.value, name.value.trim(), placement.value === 'sheet' ? props.anchorFor() : undefined)
  busy.value = false
  if (made) emit('inserted', made, placement.value)
}

function onKey(event: KeyboardEvent) {
  moveKey(event)
  if (event.key === 'Escape') {
    event.preventDefault()
    emit('close')
  }
  event.stopPropagation() // the sheet's keys are the sheet's
}

onMounted(async () => {
  if (frame.value) sized.observe(frame.value)
  void nextTick(() => {
    refit()
    firstField.value?.focus()
  })
  const [free, all] = await Promise.all([props.session.freeName('chart'), props.session.chartKinds()])
  if (!name.value) name.value = free ?? t('Chart')
  kinds.value = all
  if (all[0]) chooseKind(all[0].id)
  await autofillTitles()
})
onBeforeUnmount(() => {
  preview.stop()
  sized.disconnect()
})

defineExpose({
  /** whether the person changed anything: then another panel leaves this one open */
  isChanged: () => changed.value,
  focus: () => firstField.value?.focus(),
})
</script>

<template>
  <aside ref="root" class="chart-panel" :class="{ moving, beside }" role="region" :aria-label="t('Insert chart')" :style="{ '--dx': `${offset.x}px`, '--dy': `${offset.y}px` }" data-testid="chart-panel" @keydown="onKey">
    <header @pointerdown="startMove">
      <svg class="grip" viewBox="0 0 10 16" width="10" height="16" aria-hidden="true"><circle cx="2.5" cy="3" r="1.4" /><circle cx="7.5" cy="3" r="1.4" /><circle cx="2.5" cy="8" r="1.4" /><circle cx="7.5" cy="8" r="1.4" /><circle cx="2.5" cy="13" r="1.4" /><circle cx="7.5" cy="13" r="1.4" /></svg>
      <h2>{{ t('Insert chart') }}</h2>
      <button type="button" class="icon" :aria-label="t('Close')" @click="emit('close')">✕</button>
    </header>

    <form class="form" @submit.prevent="submit" @input="changed = true">
      <div class="body">
        <div ref="frame" class="preview" role="img" :aria-label="t('Preview of the chart')" data-testid="chart-preview" :data-shows="shown.what">
          <ChartView v-if="'figure' in shown" :session="figures" chart-id="draft" :width="previewWidth" :height="previewHeight" />
          <span v-if="shown.what === 'sample'" class="badge">{{ t('Sample data') }}</span>
        </div>
        <p v-if="shown.what === 'problem'" class="problem" role="alert">{{ shown.text }}</p>

        <div class="with-button">
          <label class="field grow">
            {{ t('Source') }}
            <select ref="firstField" v-model="chosen" data-testid="chart-source">
              <option v-if="!form.source" value="" disabled>{{ t('Choose a source') }}</option>
              <option v-if="cells" value="cells">{{ cellsLabel }}</option>
              <option v-for="c in choices" :key="c.key" :value="c.key">{{ c.label }}</option>
            </select>
          </label>
          <button type="button" class="btn" :disabled="onSlide" @click="useSelection">{{ t('Use selection') }}</button>
        </div>
        <p v-if="onSlide && !choices.length" class="hint" role="alert">{{ t('This workbook has no table or query result yet: select the cells on a sheet first.') }}</p>
        <fieldset class="inline" :disabled="!manyRows || !manyCols">
          <legend>{{ t('Series are in') }}</legend>
          <label class="radio"><input v-model="form.seriesIn" type="radio" value="columns" >{{ t('Columns') }}</label>
          <label class="radio"><input v-model="form.seriesIn" type="radio" value="rows" >{{ t('Rows') }}</label>
        </fieldset>
        <label class="check"><input v-model="form.headerRow" type="checkbox" :disabled="!manyRows || isName" >{{ t('First row is a header') }}</label>

        <fieldset v-for="group in purposes" :key="group.purpose" class="kinds sep">
          <legend>{{ group.purpose }}</legend>
          <label v-for="k in group.kinds" :key="k.id" class="kind" :class="{ on: k.id === form.chartKind }">
            <input type="radio" name="chart-kind" :value="k.id" :checked="k.id === form.chartKind" @change="chooseKind(k.id)" >{{ k.name }}
          </label>
        </fieldset>

        <div v-if="kind" class="two sep">
          <label v-for="(channel, i) in kind.channels" :key="channel.id" class="field">
            {{ channel.name }}
            <select disabled><option>{{ automatic(i) }}</option></select>
          </label>
        </div>
        <div v-if="kind" class="two">
          <label v-for="option in kind.options" :key="option.id" class="check"><input v-model="form.options[option.id]" type="checkbox" >{{ option.name }}</label>
          <label class="check"><input v-model="form.legend" type="checkbox" >{{ t('Legend') }}</label>
        </div>

        <label class="field sep">{{ t('Title (optional)') }}<input v-model="form.title" autocomplete="off" maxlength="120" ></label>
        <div v-if="kind" class="two">
          <label v-for="axis in kind.axes" :key="axis.id" class="field">{{ t('{axis} (optional)', { axis: axis.name }) }}<input v-model="form.axisTitles[axis.id]" autocomplete="off" maxlength="120" ></label>
        </div>

        <fieldset class="show-as sep">
          <legend>{{ t('Show as') }}</legend>
          <label class="radio"><input v-model="placement" type="radio" value="slide" >{{ t('A slide') }}</label>
          <label v-if="onSlide" class="radio"><input v-model="placement" type="radio" value="on_slide" >{{ t('On this slide') }}</label>
          <label v-else class="radio"><input v-model="placement" type="radio" value="sheet" >{{ t('A floating object on the sheet') }}</label>
        </fieldset>
        <label class="field">{{ t('Name of the chart') }}<input v-model="name" autocomplete="off" maxlength="60" ></label>
      </div>
      <footer>
        <button class="btn" type="button" @click="emit('close')">{{ t('Cancel') }}</button>
        <button class="btn primary" type="submit" :disabled="!canInsert">{{ busy ? t('Inserting…') : t('Insert') }}</button>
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
  border-radius: 14px;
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
.kind {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 4px 12px;
  border: 1px solid var(--line-field);
  border-radius: 999px;
  font-size: 12px;
  cursor: pointer;
}
.kind.on {
  border-color: var(--app);
  box-shadow: 0 0 0 1px var(--app);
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
