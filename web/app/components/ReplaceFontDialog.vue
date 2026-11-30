<script setup lang="ts">
// Replace… on a row of Fonts… (E3.13 slice i, `fonts-10-replace-and-notice.svg` B; D1052): the font the styles that set
// this one ask for instead. It lists this server's fonts and those the document keeps, each in its own face with how
// close it is; a name that is not here may be typed (the font is then missing). One step in the history.
import { computed, onMounted, ref } from 'vue'
import type { BaseSession } from '~/lib/base-session'
import { replaceChoices, type FontRow } from '~/lib/fonts-in-document'
import { useI18n } from '~/lib/i18n'

const { t } = useI18n()
const props = defineProps<{ session: BaseSession; replacing: FontRow; rows: FontRow[]; server: string }>()
const emit = defineEmits<{ close: [] }>()

const serverFamilies = ref<string[]>([])
const typed = ref('')
const picked = ref<string | null>(null)

onMounted(async () => {
  try {
    const answer = await fetch('/api/fonts', { credentials: 'same-origin' })
    const listing = answer.ok ? ((await answer.json()) as { fonts?: { family: string }[] }) : {}
    serverFamilies.value = (listing.fonts ?? []).map((f) => f.family)
  } catch {
    serverFamilies.value = [] // a typed name still works
  }
})

const choices = computed(() => {
  const wanted = typed.value.trim().toLowerCase()
  return replaceChoices(serverFamilies.value, props.rows, props.replacing).filter((c) => c.family.toLowerCase().includes(wanted))
})
const onServer = computed(() => choices.value.filter((c) => c.where === 'server'))
const inDocument = computed(() => choices.value.filter((c) => c.where === 'document'))
/** The font chosen: one picked from the list, else the name typed. */
const by = computed(() => picked.value ?? typed.value.trim())
const setters = computed(() => props.replacing.used_by.filter((u) => u.sets).map((u) => u.name))

async function replace() {
  if (by.value && (await props.session.replaceFont(props.replacing.family, by.value))) emit('close')
}
</script>

<template>
  <Modal :title="t('Replace {font} with…', { font: replacing.family })" :width="440" @close="emit('close')">
    <form @submit.prevent="replace">
      <input
        v-model="typed"
        class="search"
        type="text"
        :aria-label="t('Search, or type a name that is not here')"
        :placeholder="t('Search, or type a name that is not here')"
        autocomplete="off"
        spellcheck="false"
        autofocus
        data-testid="replace-name"
        @input="picked = null"
      >
      <fieldset v-for="group in [{ title: t('On {server}', { server }), list: onServer }, { title: t('In this document'), list: inDocument }]" v-show="group.list.length" :key="group.title" class="group">
        <legend>{{ group.title }}</legend>
        <label v-for="c in group.list" :key="c.family" class="choice" :data-font="c.family">
          <input v-model="picked" type="radio" name="replace-by" :value="c.family" >
          <span class="name" :style="{ fontFamily: `'${c.family}'` }">{{ c.family }}</span>
          <span class="how">{{ c.where === 'document' ? (c.sameWidths ? t('kept · same widths') : t('kept · other widths')) : c.sameWidths ? t('same widths') : t('other widths') }}</span>
        </label>
      </fieldset>
      <p class="note">
        {{
          setters.length === 1
            ? t('Changes 1 style ({styles}). One step in the history; undo brings {font} back.', { styles: setters.join(', '), font: replacing.family })
            : t('Changes {n} styles ({styles}). One step in the history; undo brings {font} back.', { n: setters.length, styles: setters.join(', '), font: replacing.family })
        }}
      </p>
      <div class="buttons">
        <button class="btn" type="button" @click="emit('close')">{{ t('Cancel') }}</button>
        <button class="btn primary" type="submit" :disabled="!by" data-testid="replace-confirm">{{ t('Replace') }}</button>
      </div>
    </form>
  </Modal>
</template>

<style scoped>
.search {
  width: 100%;
  height: 32px;
  padding: 0 10px;
  border: 1px solid var(--line-field);
  border-radius: 8px;
  box-sizing: border-box;
}
.group {
  border: 0;
  margin: 10px 0 0;
  padding: 0;
  max-height: 32vh;
  overflow-y: auto;
}
.group legend {
  font-size: 11px;
  letter-spacing: 0.06em;
  text-transform: uppercase;
  color: var(--muted);
  padding: 0;
}
.choice {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 5px 4px;
  border-radius: 6px;
}
.choice:hover {
  background: color-mix(in srgb, var(--mist) 50%, transparent);
}
.name {
  flex: 1;
  font-size: 15px;
}
.how,
.note {
  color: var(--muted);
  font-size: 12px;
}
.note {
  margin: 12px 0 0;
}
.buttons {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  margin-top: 14px;
}
</style>
