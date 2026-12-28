<script setup lang="ts">
// The Share window on a claudia device (E18.14, Taiga #1214; mock 1): who is in the document, and inviting somebody with a
// one-time code, which is shown once. Changing what somebody may do, removing them and the recovery key come with E18.9.
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import OneTimeCode from '~/components/dialogs/OneTimeCode.vue'
import SendDocumentDialog from '~/components/dialogs/SendDocumentDialog.vue'
import InfoMark from '~/components/ui/InfoMark.vue'
import Modal from '~/components/ui/Modal.vue'
import TransText from '~/components/ui/TransText.vue'
import { useI18n } from '~/lib/i18n'
import { roleName } from '~/lib/people'
import type { RosterEntry } from '~/lib/protocol-4.generated'
import type { DevicePeople, Invited } from '~/lib/protocol-4/invitations'

const { t } = useI18n()
const props = defineProps<{
  invitations: DevicePeople
  /** What the document is called. */
  doc: string
  /** What is sent to who was invited: the document's id, its own name, and its app. */
  document: { id: string; name: string; app: 'computes' | 'composes' | 'creates' }
  me: { user: string; role: string }
  /** Counts the changes of the list. */
  changes: number
}>()
const emit = defineEmits<{ close: [] }>()

const isOwner = props.me.role === 'owner'
const people = ref<RosterEntry[]>([])
const unknown = ref(false)
const name = ref('')
const role = ref<'editor' | 'viewer'>('editor')
const nameField = ref<HTMLInputElement | null>(null)
const nameError = ref('')
const error = ref('')
const busy = ref(false)
/** Whom a new code is asked for, before it is made: the older one stops working. */
const asksFor = ref<string | null>(null)
/** The code just made, and for whom: shown until the person goes on, and then gone. */
const made = ref<{ code: string; user: string; again: boolean } | null>(null)
/** Whether the document is being sent to whom the code was just made for. */
const sending = ref(false)
const usedTwice = computed(() => people.value.filter((person) => person.state === 'code_used_twice').map((person) => person.user))

async function load() {
  const list = await props.invitations.list()
  unknown.value = list === null
  if (list) people.value = list
}
onMounted(load)
watch(() => props.changes, load)

async function invite() {
  const user = name.value.trim()
  if (!user || busy.value) return
  nameError.value = ''
  const answer = await makes(user, false, () => props.invitations.invite(user, role.value))
  if (answer && 'taken' in answer) {
    nameError.value = t('There is already a {user} in this document. Choose another name, such as “{user} K”.', { user })
    await nextTick()
    nameField.value?.focus()
  }
}

async function makeNewCode() {
  const user = asksFor.value
  if (user === null || busy.value) return
  await makes(user, true, () => props.invitations.newCode(user))
  asksFor.value = null
}

async function makes(user: string, again: boolean, ask: () => Promise<Invited>): Promise<Invited> {
  busy.value = true
  error.value = ''
  const answer = await ask()
  busy.value = false
  if ('code' in answer) {
    made.value = { code: answer.code, user, again }
    name.value = ''
  } else if ('refused' in answer) {
    error.value = answer.refused
  }
  await load()
  return answer
}

/** Forgets the code: it can't be shown again. */
function goOn() {
  made.value = null
  sending.value = false
}

/** How `person` stands, when they are no user like the others. */
function standing(person: RosterEntry): string {
  switch (person.state) {
    case 'invited':
      return t('invited, hasn’t opened it yet')
    case 'unconfirmed':
      return t('has opened it, not confirmed yet')
    case 'code_used_twice':
      return t('code used twice, nobody got in')
    case 'user_code_tried_again':
      return t('someone tried the code again and didn’t get in')
    default:
      return ''
  }
}
const getsNewCode = (person: RosterEntry) => isOwner && ['invited', 'unconfirmed', 'code_used_twice'].includes(person.state)
</script>

<template>
  <SendDocumentDialog
    v-if="made && sending"
    :document="document.id"
    :name="document.name"
    :app="document.app"
    :only-user="false"
    :invited="made"
    @close="(sent) => (sent ? emit('close') : goOn())"
  />
  <!-- a click beside it would lose the code, which is shown only now -->
  <Modal v-else-if="made" :key="'made'" :title="made.again ? t('A new code for {user}', { user: made.user }) : t('{user} is invited', { user: made.user })" locked @close="goOn">
    <p>{{ made.again ? t('Tell {user} this code yourself.', { user: made.user }) : t('Tell {user} this code yourself, by phone for example:', { user: made.user }) }}</p>
    <OneTimeCode :code="made.code" />
    <p v-if="made.again" class="lead">{{ t('It works once and is shown only now.') }}</p>
    <template v-else>
      <TransText tag="p" class="lead" :text="t('{user} opens “{doc}” with the name {name} and this code, and chooses a password. The code works once.', { user: made.user, doc })">
        <template #name><b>{{ made.user }}</b></template>
      </TransText>
      <p class="note"><InfoMark /><span>{{ t('The code is shown only now, and is not sent with the document. If it gets lost, make a new one in Share.') }}</span></p>
    </template>
    <div v-if="made.again" class="buttons"><button class="btn primary" type="button" @click="goOn">{{ t('Done') }}</button></div>
    <div v-else class="send">
      <p>{{ t('{user} also needs the document itself.', { user: made.user }) }}</p>
      <div class="buttons">
        <button class="btn primary" type="button" @click="sending = true">{{ t('Send it to a device…') }}</button>
        <button class="btn" type="button" @click="goOn">{{ t('Done') }}</button>
      </div>
    </div>
  </Modal>
  <Modal v-else-if="asksFor !== null" :key="'asks'" :title="t('Make a new code for {user}?', { user: asksFor })" @close="asksFor = null">
    <p>{{ t('The old code stops working. On a device that isn’t connected right now, it stops working once that device is connected again.') }}</p>
    <div class="buttons">
      <button class="btn" type="button" :disabled="busy" @click="asksFor = null">{{ t('Cancel') }}</button>
      <button class="btn primary" type="button" :disabled="busy" @click="makeNewCode">{{ t('Make a new code') }}</button>
    </div>
  </Modal>
  <Modal v-else :key="'share'" :title="t('Share this document')" @close="emit('close')">
    <section class="people">
      <h3>{{ t('People in this document') }}</h3>
      <p v-if="unknown" class="error" role="alert">{{ t('The connection to your device was lost.') }}</p>
      <ul class="roster">
        <li v-for="person in people" :key="person.user">
          <span class="who">
            {{ person.user }}<small v-if="person.user === me.user && person.state.startsWith('user')"> · {{ t('you') }}</small>
            <small v-if="standing(person)" class="standing" :class="{ wrong: person.state === 'code_used_twice' }">{{ standing(person) }}</small>
          </span>
          <span class="role">{{ roleName(person.role) }}</span>
          <button v-if="getsNewCode(person)" class="btn" type="button" :aria-label="t('New code for {user}…', { user: person.user })" @click="asksFor = person.user">{{ t('New code…') }}</button>
        </li>
      </ul>
      <p v-for="user in isOwner ? usedTwice : []" :key="user" class="note wrong" role="note">
        <InfoMark /><span>{{ t('{user}’s code was used on two devices.', { user }) }}<br >{{ t('One of them may not be {user}’s, so claudia let neither in. Ask {user} about it, then make a new code.', { user }) }}</span>
      </p>
    </section>
    <form v-if="isOwner" class="form" @submit.prevent="invite">
      <h3>{{ t('Invite someone') }}</h3>
      <div class="fields">
        <label class="field">{{ t('Name') }}<input ref="nameField" v-model="name" name="invite-name" autocomplete="off" :aria-invalid="nameError ? 'true' : undefined" :aria-describedby="nameError ? 'invite-error' : undefined" ></label>
        <label class="field">{{ t('May') }}<select v-model="role" name="invite-role"><option value="editor">{{ t('edit') }}</option><option value="viewer">{{ t('only look') }}</option></select></label>
      </div>
      <p v-if="nameError" id="invite-error" class="error" role="alert">{{ nameError }}</p>
      <p v-else class="hint">{{ t('claudia gives you a one-time code to pass on. The password is chosen by the person you invite; you never see it.') }}</p>
      <p v-if="error" class="error" role="alert">{{ error }}</p>
      <div class="buttons">
        <button class="btn primary" type="submit" :disabled="busy || !name.trim()">{{ t('Invite') }}</button>
        <button class="btn" type="button" @click="emit('close')">{{ t('Done') }}</button>
      </div>
    </form>
    <p class="note not-encrypted" role="note" data-testid="not-encrypted">
      <InfoMark /><span>{{ t('The file itself isn’t encrypted yet. Anyone who gets hold of the file can read it, without a password.') }}</span>
    </p>
    <div v-if="!isOwner" class="buttons"><button class="btn primary" type="button" @click="emit('close')">{{ t('Done') }}</button></div>
  </Modal>
</template>

<style scoped>
p {
  margin: 0;
}
.lead,
.hint,
.role {
  color: var(--muted);
}
.hint {
  font-size: 12px;
}
.error,
.standing.wrong {
  color: var(--rose);
}
.note {
  display: flex;
  gap: 10px;
  padding: 11px 13px;
  border-radius: 9px;
  background: color-mix(in srgb, var(--iris) 10%, var(--surface));
}
.not-encrypted {
  background: color-mix(in srgb, var(--apricot) 20%, var(--surface));
}
.note.wrong {
  background: color-mix(in srgb, var(--rose) 12%, var(--surface));
}
h3 {
  margin: 0;
  font: 500 12px/1 var(--font-ui);
  letter-spacing: 0.06em;
  text-transform: uppercase;
  color: var(--muted);
}
.people,
.send,
.form {
  display: grid;
  gap: 12px;
}
.send,
.form {
  padding-top: 14px;
  border-top: 1px solid var(--line);
}
.fields {
  display: grid;
  grid-template-columns: 2fr 1fr;
  gap: 10px;
}
.fields input[aria-invalid] {
  border-color: var(--rose);
}
.roster {
  display: grid;
  gap: 10px;
  margin: 0;
  padding: 0;
  list-style: none;
}
.roster li {
  display: flex;
  align-items: center;
  gap: 10px;
}
.who {
  flex: 1;
  min-width: 0;
  overflow-wrap: anywhere;
}
.standing {
  display: block;
  color: var(--muted);
}
.buttons {
  display: flex;
  gap: 10px;
}
</style>
