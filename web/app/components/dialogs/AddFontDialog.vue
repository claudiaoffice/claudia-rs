<script setup lang="ts">
// Add font… on a line of Fonts… (E3.13 slice k; `fonts-9-add-font.svg` A and B; D1056, D1057): the real font for a
// missing one or one shown in a stand-in. Check first: each chosen file gets one line (family, style, size, and whether
// it may be kept, a refusal in words) and nothing changes. Then where it goes: only to this document (kept in it, a
// step of its own) or to the server, which asks for the administrator's sign-in when this tab has none; the server
// refuses everyone else. What the dialog says is `lib/add-font.ts`'s.
import { computed, onMounted, ref, watch } from 'vue'
import AdminSignIn from '~/components/admin/AdminSignIn.vue'
import {
  addable,
  canSignInHere,
  checkVerdict,
  defaultDestination,
  fileDescription,
  keptSize,
  licenceNote,
  localCheck,
  serverRefusal,
  stylesNotChosen,
  type Destination,
  type FontFileCheck,
} from '~/lib/add-font'
import { useAdminSession } from '~/lib/admin-session'
import type { DocumentWindowSession } from '~/lib/window-session'
import type { FontRow, KeepLimits } from '~/lib/fonts-in-document'
import { useI18n } from '~/lib/i18n'
import { chooseLocalFile } from '~/lib/local-files'
import { toBase64 } from '~/lib/shell-bridge'

const { t } = useI18n()
const props = defineProps<{ session: DocumentWindowSession; row: FontRow; server: string; limits: KeepLimits }>()
const emit = defineEmits<{ close: [] }>()

const admin = useAdminSession()
const lines = ref<FontFileCheck[]>([])
const destination = ref<Destination>('document')
const busy = ref(false)
const error = ref('')
const picker = ref<HTMLInputElement | null>(null)
const signIn = ref<InstanceType<typeof AdminSignIn> | null>(null)
/** The sign-in this page can give is its own server's: a document on another server is only kept in the document. */
const serverReachable = canSignInHere(props.session.state.host, location.host)
const family = computed(() => props.row.family)
const files = computed(() => addable(lines.value, destination.value))
const checked = computed(() => lines.value.map((line) => ({ line, verdict: checkVerdict(line, family.value, props.limits) })))
const notChosen = computed(() => stylesNotChosen(lines.value))
/** Why the server cannot be chosen for these files: Windows or Office supplies them (D1806); they may still be kept. */
const notOnServer = computed(() => serverRefusal(lines.value, family.value))
watch(notOnServer, (refusal) => {
  if (refusal && destination.value === 'server') destination.value = 'document'
})

onMounted(async () => {
  destination.value = defaultDestination(serverReachable && (await admin.refresh()))
})

function choose() {
  void chooseLocalFile(picker.value, (file) => void take([file]))
}

function picked(event: Event) {
  const input = event.target as HTMLInputElement
  void take(Array.from(input.files ?? [])).then(() => {
    input.value = '' // so the same file can be chosen again
  })
}

/** Check each file, one line each; a file chosen again replaces its line. */
async function take(chosen: File[]) {
  busy.value = true
  try {
    for (const file of chosen) {
      const line = localCheck(file.name, file.size, props.limits) ?? (await props.session.checkFontFile(family.value, file.name, toBase64(new Uint8Array(await file.arrayBuffer()))))
      if (line) lines.value = [...lines.value.filter((l) => !l.sha256 || l.sha256 !== line.sha256), line]
    }
  } finally {
    busy.value = false
  }
}

async function add() {
  if (!files.value.length || busy.value) return
  busy.value = true
  error.value = ''
  try {
    if (destination.value === 'document') {
      if (await props.session.addFont(family.value, files.value)) emit('close')
      return
    }
    const token = await signIn.value?.token()
    if (!token) return
    const licence = licenceNote(null, props.session.state.doc)
    const refused = await props.session.addFontToServer({ family: family.value, admin: token, licence, files: files.value })
    if (!refused) emit('close')
    else if (refused.code === 'unauthorized') await signIn.value?.ended(t('{server} did not take this sign-in; sign in again. Nothing was added.', { server: props.server }))
    else error.value = refused.message
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <Modal :title="t('Add a font for {font}', { font: family })" :width="720" @close="emit('close')">
    <form class="form" @submit.prevent="add">
      <div class="pick">
        <button type="button" class="btn" data-testid="add-font-choose" @click="choose">{{ lines.length ? t('Add more files…') : t('Choose files…') }}</button>
        <input ref="picker" type="file" multiple accept=".ttf,.otf,font/ttf,font/otf" class="sr-only" tabindex="-1" aria-hidden="true" data-testid="add-font-files" @change="picked" >
        <span class="muted">{{ t('TrueType or OpenType files of {font}. Nothing changes before you press Add font.', { font: family }) }}</span>
      </div>
      <div role="status">
        <p v-if="busy" class="muted">{{ t('Checking the files…') }}</p>
      </div>
      <ul v-if="lines.length" class="checks" :aria-label="t('The files, checked')" data-testid="add-font-lines">
        <li v-for="{ line, verdict } in checked" :key="line.sha256 || line.name" class="check" :class="{ bad: !verdict.ok }" :data-file="line.name">
          <div class="head">
            <span class="file">{{ line.name }}</span>
            <span class="verdict" data-testid="add-font-verdict">{{ verdict.words }}</span>
          </div>
          <div class="description" data-testid="add-font-description">{{ fileDescription(line) }}</div>
          <div v-if="verdict.why" class="why" data-testid="add-font-why">{{ verdict.why }}</div>
          <div v-if="verdict.note" class="note" data-testid="add-font-note">{{ verdict.note }}</div>
        </li>
      </ul>
      <p v-if="notChosen" class="muted" data-testid="add-font-not-chosen">{{ notChosen }}</p>

      <fieldset class="where">
        <legend>{{ t('Where should it go?') }}</legend>
        <label class="choice">
          <input v-model="destination" type="radio" name="add-font-to" value="server" :disabled="!serverReachable || !!notOnServer" :aria-describedby="notOnServer ? 'add-font-not-on-server' : undefined" data-testid="add-font-to-server" >
          <span>
            <span class="choice-name">{{ t('Add to {server}', { server }) }}</span>
            <span class="choice-sub">{{ t('Every document on this server can use it. Only this server’s people receive it; its file never leaves with a download or an export, and a PDF carries only the letters it uses. Needs the server administrator’s sign-in.') }}</span>
            <span v-if="!serverReachable" class="choice-sub">{{ t('This page cannot sign in to {server}: open its settings from its own address.', { server }) }}</span>
            <span v-if="notOnServer" id="add-font-not-on-server" class="choice-sub why" data-testid="add-font-not-on-server">{{ notOnServer }}</span>
          </span>
        </label>
        <AdminSignIn v-if="destination === 'server'" ref="signIn" class="indent" :admin="admin" :server="server" />
        <label class="choice">
          <input v-model="destination" type="radio" name="add-font-to" value="document" data-testid="add-font-to-document" >
          <span>
            <span class="choice-name">{{ t('Only to this document') }}</span>
            <span class="choice-sub">{{ t('kept inside it ({size}); it goes along when the document is downloaded', { size: keptSize(lines) }) }}</span>
          </span>
        </label>
      </fieldset>

      <p v-if="error" class="why" role="alert">{{ error }}</p>
      <div class="buttons">
        <span v-if="lines.length && !files.length" class="muted" data-testid="add-font-nothing">{{ t('Nothing to add: no file passed the check.') }}</span>
        <button class="btn" type="button" @click="emit('close')">{{ t('Cancel') }}</button>
        <button class="btn primary" type="submit" :disabled="busy || !files.length" data-testid="add-font-confirm">{{ t('Add font') }}</button>
      </div>
    </form>
  </Modal>
</template>

<style scoped>
.form {
  display: grid;
  gap: 12px;
}
.pick {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 8px 12px;
}
.muted,
.description,
.note,
.choice-sub {
  color: var(--muted);
  font-size: 12px;
}
.checks {
  list-style: none;
  margin: 0;
  padding: 0;
  display: grid;
  gap: 6px;
}
.check {
  border: 1px solid var(--line);
  border-radius: 8px;
  padding: 8px 12px;
}
.head {
  display: flex;
  justify-content: space-between;
  gap: 12px;
}
.file {
  font-weight: 500;
}
.verdict {
  font-weight: 500;
  color: color-mix(in srgb, var(--teal) 72%, var(--text));
}
.bad .verdict,
.why {
  color: color-mix(in srgb, var(--rose) 72%, var(--text));
}
.why,
.note {
  margin-top: 4px;
}
.why {
  font-size: 12px;
}
.where {
  border: 0;
  margin: 0;
  padding: 0;
  display: grid;
  gap: 10px;
}
.where legend {
  font-weight: 600;
  margin-bottom: 6px;
}
.choice {
  display: flex;
  gap: 10px;
  align-items: flex-start;
}
.choice > span {
  display: grid;
  gap: 2px;
}
.choice-name {
  font-weight: 600;
}
.indent {
  margin-left: 26px;
}
.buttons {
  display: flex;
  justify-content: flex-end;
  align-items: center;
  gap: 8px;
}
.buttons .muted {
  margin-right: auto;
}
</style>
