<script setup lang="ts">
// The one-time code of somebody just invited, to pass on (E18.14): large in the window that says they are invited (mock 1, B), and in
// one line with their name where the document is sent to them (mock 3, C).
import { ref } from 'vue'
import { writeClipboardText } from '~/lib/clipboard'
import { useI18n } from '~/lib/i18n'
import TransText from '~/components/ui/TransText.vue'

const props = defineProps<{
  code: string
  /** Whose it is, where the window doesn't say it. */
  user?: string
}>()
const { t } = useI18n()
const copied = ref('')

async function copy() {
  copied.value = ''
  const done = await writeClipboardText(props.code)
  copied.value = done ? t('Copied.') : t('Your browser would not copy it: select the code and copy it yourself.')
}
</script>

<template>
  <div class="made" :class="{ small: user }">
    <p v-if="user">
      <TransText tag="span" :text="t('{user}’s code: {code}', { user })"><template #code><code data-testid="one-time-code">{{ code }}</code></template></TransText>
      <span class="aside">{{ t('Tell {user} yourself; it isn’t sent along.', { user }) }}</span>
    </p>
    <code v-else data-testid="one-time-code">{{ code }}</code>
    <button class="btn" type="button" @click="copy">{{ t('Copy') }}</button>
  </div>
  <p class="hint" role="status">{{ copied }}</p>
</template>

<style scoped>
p {
  margin: 0;
}
.made {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 12px 18px;
  border-radius: 12px;
  background: var(--mist);
  color: var(--ink); /* `--mist` stays light in dark mode; the code must not go unreadable there */
}
.made > p {
  min-width: 0;
  display: grid;
  gap: 2px;
  overflow-wrap: anywhere;
}
.aside {
  font-size: 12.5px;
}
code {
  font: 500 28px/1.3 var(--font-mono);
  letter-spacing: 0.06em;
  user-select: all;
}
.small code {
  font-size: 15px;
}
.hint {
  color: var(--muted);
  font-size: 12px;
}
</style>
