<script setup lang="ts">
// The administrator's sign-in inside a document's dialog (E3.13 slice k; D151, D153; `fonts-9-add-font.svg` A3 and C):
// a name in a document is never an administrator, so the name and the password are asked, and the server decides. It
// is the same sign-in as Server settings' (`useAdminSession`): kept for this tab only, and a tab already signed in is
// not asked again. `token()` gives the token to send, signing in first when needed; a wrong password says so here.
import { ref } from 'vue'
import { useI18n } from '~/lib/i18n'
import type { useAdminSession } from '~/lib/admin-session'

const { t } = useI18n()
const props = defineProps<{ admin: ReturnType<typeof useAdminSession>; server: string }>()

const name = ref('')
const password = ref('')
const error = ref('')

/** The token of this tab's sign-in, signing in with the name and password first when there is none; `null` (and the
 *  reason, in words, under the fields) when that did not work. */
async function token(): Promise<string | null> {
  error.value = ''
  if (props.admin.name.value && props.admin.token.value) return props.admin.token.value
  const refused = await props.admin.login(name.value.trim(), password.value)
  password.value = ''
  if (refused) {
    error.value = t('That did not work: {reason}. Nothing was added.', { reason: refused })
    return null
  }
  return props.admin.token.value
}

/** The server no longer takes this tab's sign-in (it ended): ask for it again. */
async function ended(message: string) {
  await props.admin.refresh() // forgets a token the server no longer knows
  error.value = message
}

defineExpose({ token, ended })
</script>

<template>
  <div class="sign-in" data-testid="admin-sign-in">
    <p v-if="admin.name.value" class="signed">{{ t('Signed in as {name} ✓', { name: admin.name.value }) }}</p>
    <template v-else>
      <div class="fields">
        <label>
          {{ t('Administrator name') }}
          <input v-model="name" autocomplete="username" required data-testid="admin-name" >
        </label>
        <label>
          {{ t('Password') }}
          <input v-model="password" type="password" autocomplete="current-password" required data-testid="admin-password" >
        </label>
      </div>
      <p class="note">{{ t('This tab is not signed in to {server}’s settings.', { server }) }}</p>
    </template>
    <p v-if="error" class="error" role="alert" data-testid="admin-error">{{ error }}</p>
  </div>
</template>

<style scoped>
.sign-in {
  display: grid;
  gap: 6px;
}
.fields {
  display: flex;
  flex-wrap: wrap;
  gap: 12px;
}
.fields label {
  display: grid;
  gap: 4px;
  font-size: 11px;
  font-weight: 500;
  color: var(--muted);
}
.fields input {
  width: 220px;
  height: 30px;
  padding: 0 10px;
  border: 1px solid var(--line-field);
  border-radius: 7px;
}
.note,
.signed,
.error {
  margin: 0;
  font-size: 12px;
}
.note {
  color: var(--muted);
}
.signed {
  color: color-mix(in srgb, var(--teal) 72%, var(--text));
  font-weight: 500;
}
.error {
  color: color-mix(in srgb, var(--rose) 72%, var(--text));
}
</style>
