<script setup lang="ts">
// What an import or an export loses, and what it changes (D3242): two lists under headings, or one calm line. The words
// are the way's own.
import { computed } from 'vue'
import type { ReportWords } from '~/lib/loss-lines'
import type { Loss, LossEffect } from '~/lib/protocol-4.generated'

const props = defineProps<{ losses: Loss[]; words: ReportWords; way: 'import' | 'export' }>()

const EFFECTS: LossEffect[] = ['gone', 'changed']
const groups = computed(() =>
  EFFECTS.map((effect) => ({
    id: `${props.way}-${effect}`,
    effect,
    head: props.words.heads[effect],
    lines: props.losses.filter((loss) => loss.effect === effect).map((loss) => ({ kind: loss.kind, ...props.words.line(loss) })),
  })).filter(({ lines }) => lines.length > 0),
)
</script>

<template>
  <p v-if="!losses.length" class="all">
    <svg class="mark" viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="7.2" /><path d="M4.8 8.2L7.1 10.5L11.3 5.7" /></svg>
    {{ words.nothing }}
  </p>
  <template v-else>
    <section v-for="{ id, effect, head, lines } in groups" :key="effect" class="group" :class="effect">
      <h3 :id="id">{{ head }}</h3>
      <!-- Without marks a list is no list to Safari's screen reader, unless it says so. -->
      <ul role="list" :aria-labelledby="id" :data-testid="id">
        <li v-for="line in lines" :key="line.kind" :data-loss="line.kind">
          <svg class="mark" viewBox="0 0 16 16" aria-hidden="true">
            <circle cx="8" cy="8" r="7.2" />
            <path :d="effect === 'gone' ? 'M4.6 8H11.4' : 'M4.4 9.2C6 5.8 7.3 6.6 8 8C8.7 9.4 10.2 10.2 11.6 6.8'" />
          </svg>
          <div class="words">
            <div class="title">{{ line.title }}</div>
            <div class="hint">{{ line.hint }}</div>
            <!-- the file's or the document's own words, which may run the other way -->
            <div v-if="line.details.length" class="hint">
              <template v-for="(detail, i) in line.details" :key="i">{{ i ? ', ' : '' }}<q><bdi>{{ detail }}</bdi></q></template>{{ line.more ? ', …' : '' }}
            </div>
          </div>
        </li>
      </ul>
    </section>
    <p class="hint">{{ words.rest }}</p>
  </template>
</template>

<style scoped>
.group {
  display: grid;
  gap: 14px;
  border-top: 1px solid var(--line);
  padding-top: 16px;
}
h3 {
  margin: 0;
  font: 500 12px/1 var(--font-ui);
  letter-spacing: 0.06em;
  text-transform: uppercase;
  color: var(--muted);
}
ul {
  display: grid;
  gap: 14px;
  list-style: none;
  margin: 0;
  padding: 0;
}
li {
  display: flex;
  gap: 10px;
  align-items: flex-start;
}
.words {
  min-width: 0;
  overflow-wrap: anywhere;
}
.title {
  font-weight: 500;
}
.hint {
  margin: 0;
  color: var(--muted);
  font-size: 12.5px;
}
.mark {
  flex: none;
  width: 16px;
  height: 16px;
  margin-top: 2px;
  fill: none;
  /* iris and rose, each with its lighter one in the dark */
  stroke: var(--tint-since);
  stroke-width: 1.6;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.gone .mark {
  stroke: var(--tint-now);
}
.all {
  display: flex;
  gap: 10px;
  align-items: center;
  margin: 0;
  padding: 10px 12px;
  border-radius: 9px;
  background: color-mix(in srgb, var(--teal) 12%, var(--surface));
  font-size: 13px;
}
.all .mark {
  margin-top: 0;
  stroke: var(--teal-dark);
}
:root[data-theme='dark'] .all .mark {
  stroke: var(--teal-light);
}
</style>
