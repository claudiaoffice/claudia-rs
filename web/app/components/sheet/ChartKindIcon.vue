<!-- The icon of a chart kind in the chart panel's picker (E6.33 #607): a small drawing of what the kind looks like, in the
     colour of the text around it, so it follows light and dark. A kind without a drawing of its own gets the bar's.
     It says nothing to a screen reader: the choice it is on has the kind's name. -->
<template>
  <svg viewBox="0 0 24 24" :width="size" :height="size" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">
    <g v-if="kind === 'line'">
      <path d="M3 20 H21" opacity=".45" />
      <path d="M4 16 L9 10 L13 13 L20 5" />
    </g>
    <g v-else-if="kind === 'area'">
      <path d="M3 20 H21" opacity=".45" />
      <path d="M4 16 L9 10 L13 13 L20 6 V19 H4 Z" fill="currentColor" fill-opacity=".25" />
    </g>
    <g v-else-if="kind === 'scatter'">
      <path d="M3 20 H21 M3 20 V4" opacity=".45" />
      <circle cx="8" cy="15" r="1.4" fill="currentColor" />
      <circle cx="11" cy="11" r="1.4" fill="currentColor" />
      <circle cx="15" cy="13" r="1.4" fill="currentColor" />
      <circle cx="18" cy="7" r="1.4" fill="currentColor" />
    </g>
    <g v-else-if="kind === 'pie'">
      <circle cx="12" cy="12" r="8" />
      <path d="M12 4 V12 L19 15.5" />
      <path d="M12 12 L5.5 16.5" />
    </g>
    <g v-else-if="kind === 'histogram'">
      <path d="M3 20 H21" opacity=".45" />
      <path d="M4 20 V14 H8 V8 H12 V5 H16 V11 H20 V20" />
    </g>
    <g v-else-if="kind === 'box'">
      <path d="M8 3 V7 M8 15 V20 M6 3 H10 M6 20 H10" />
      <rect x="5" y="7" width="6" height="8" rx="1" />
      <path d="M5 11 H11" />
      <path d="M16 6 V9 M16 15 V18 M14 6 H18 M14 18 H18" />
      <rect x="13" y="9" width="6" height="6" rx="1" />
    </g>
    <g v-else-if="kind === 'heatmap'">
      <rect x="4" y="4" width="5" height="5" rx="1" fill="currentColor" fill-opacity=".2" />
      <rect x="10" y="4" width="5" height="5" rx="1" fill="currentColor" fill-opacity=".7" />
      <rect x="16" y="4" width="4" height="5" rx="1" fill="currentColor" fill-opacity=".45" />
      <rect x="4" y="10" width="5" height="5" rx="1" fill="currentColor" fill-opacity=".85" />
      <rect x="10" y="10" width="5" height="5" rx="1" fill="currentColor" fill-opacity=".35" />
      <rect x="16" y="10" width="4" height="5" rx="1" fill="currentColor" fill-opacity=".6" />
      <rect x="4" y="16" width="5" height="4" rx="1" fill="currentColor" fill-opacity=".4" />
      <rect x="10" y="16" width="5" height="4" rx="1" fill="currentColor" fill-opacity=".9" />
      <rect x="16" y="16" width="4" height="4" rx="1" fill="currentColor" fill-opacity=".15" />
    </g>
    <g v-else>
      <path d="M3 20 H21" opacity=".45" />
      <path d="M6 20 V11 M10 20 V6 M14 20 V14 M18 20 V9" stroke-width="2.6" />
    </g>
  </svg>
</template>

<script setup lang="ts">
withDefaults(defineProps<{ kind: string; size?: number }>(), { size: 22 })
</script>
