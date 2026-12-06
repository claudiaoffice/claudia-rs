<script setup lang="ts">
// Help ▸ About claudia (D120/D126, D28): the app's own logo, its name, three outbound links — Website, Report an Issue,
// Legal — and Data and licences, the sources of the language data on this server (E17.9, D1852).
//
// The one About dialog of every client (D1854): a plain browser tab, and the Windows, macOS and Linux clients, whose
// native menu sends Help ▸ About to the page (the document's menus, and the start page, CODE-94). The Linux client had
// a dialog of its own until D1854; with the server's data in it, two copies could not be kept alike. The
// version shown is the shell-contract version both sides already agree on, not a separate build number, since the suite
// doesn't version itself independently of the contract yet (the Linux shell's own `__version__` is that build
// number, and has no web equivalent to show here).
import { ref } from 'vue'
import { APP_NAME, SHELL_CONTRACT_VERSION } from '~/lib/shell-bridge'
import { useI18n } from '~/lib/i18n'
import { type LanguageData, languageName, loadLanguageData } from '~/lib/language-data'

const { t, locale } = useI18n()

defineProps<{ app: 'composes' | 'computes' | 'creates' }>()
const emit = defineEmits<{ close: [] }>()

const TITLE = APP_NAME

const LINKS: { label: string; href: string }[] = [
  { get label() { return t('Website') }, href: 'https://www.claudia-office.de' },
  { get label() { return t('Report an Issue') }, href: 'https://github.com/claudiaoffice/claudia/issues' },
  { get label() { return t('Legal') }, href: 'https://github.com/claudiaoffice/claudia/blob/main/LICENSE' },
]
const LIBRARIES = 'https://github.com/claudiaoffice/claudia/blob/main/docs/third-party.md'

// Read from the server the first time the section is opened, not with the dialog: most people never open it.
const data = ref<LanguageData | 'loading' | 'failed' | null>(null)
async function onToggle(event: Event): Promise<void> {
  if (!(event.target as HTMLDetailsElement).open || (data.value !== null && data.value !== 'failed')) return
  data.value = 'loading'
  data.value = await loadLanguageData()
}
</script>

<template>
  <Modal :title="t('About claudia')" @close="emit('close')">
    <div class="about">
      <AppIcon :size="64" :app="app" />
      <h3>{{ TITLE[app] }}</h3>
      <p class="version mono">{{ t('Shell contract v{SHELL_CONTRACT_VERSION}', { SHELL_CONTRACT_VERSION }) }}</p>
      <div class="links">
        <a v-for="link in LINKS" :key="link.label" class="btn" :href="link.href" target="_blank" rel="noopener">{{ link.label }}</a>
      </div>
      <details class="data" @toggle="onToggle">
        <summary>{{ t('Data and licences') }}</summary>
        <p v-if="data === 'loading'" class="note">{{ t('Loading…') }}</p>
        <p v-else-if="data === 'failed'" class="note" role="alert">{{ t('The server did not say which language data it has.') }}</p>
        <template v-else-if="data">
          <p v-if="!data.languages.length" class="note">{{ t('This server has no language data for the writing tools.') }}</p>
          <section v-for="language in data.languages" :key="language.tag" :aria-label="languageName(language.tag, locale)">
            <h4>{{ languageName(language.tag, locale) }}</h4>
            <ul>
              <li v-for="source in language.sources" :key="source.source">
                <a :href="source.url" target="_blank" rel="noopener">{{ source.source }}</a>
                <span class="licence">{{ source.licence }}</span>
              </li>
            </ul>
          </section>
        </template>
        <p class="note"><a :href="LIBRARIES" target="_blank" rel="noopener">{{ t('Libraries claudia uses') }}</a></p>
      </details>
      <button class="btn primary" type="button" @click="emit('close')">{{ t('Close') }}</button>
    </div>
  </Modal>
</template>

<style scoped>
.about {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
  text-align: center;
  padding-top: 4px;
}
h3 {
  margin: 10px 0 0;
  font: 500 17px var(--font-ui);
  color: var(--text);
}
.version {
  margin: 0 0 10px;
  font-size: 12px;
  color: var(--muted);
}
.links {
  display: flex;
  flex-direction: column;
  gap: 8px;
  align-self: stretch;
}
.links .btn {
  text-align: center;
  text-decoration: none;
  color: var(--text);
}
.data {
  align-self: stretch;
  margin-top: 8px;
  text-align: left;
  font-size: 12px;
  color: var(--text);
}
.data summary {
  cursor: pointer;
  text-align: center;
  color: var(--muted);
}
.data h4 {
  margin: 10px 0 4px;
  font: 500 12px var(--font-ui);
}
.data ul {
  margin: 0;
  padding-left: 16px;
}
.data li {
  margin: 2px 0;
}
.data .licence {
  margin-left: 6px;
  color: var(--muted);
}
.data .note {
  margin: 8px 0 0;
  color: var(--muted);
}
.about > .btn.primary {
  margin-top: 8px;
  align-self: center;
}
</style>
