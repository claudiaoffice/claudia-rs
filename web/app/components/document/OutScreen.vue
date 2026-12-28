<script setup lang="ts">
// The person came in with a one-time code and is out (Taiga #1214, D3195): why, and the text to copy.
import { computed, onMounted, ref } from 'vue'
import TextToCopyScreen from '~/components/document/TextToCopyScreen.vue'
import type { WhyOut } from '~/lib/protocol-4.generated'
import { outWords, type DevicePeople } from '~/lib/protocol-4/invitations'

const props = defineProps<{ why: WhyOut; name: string; invitations: DevicePeople; text: () => string }>()
const emit = defineEmits<{ leave: [] }>()

/** Who can make a new code; `null` until the device has said, or when it doesn't. */
const owner = ref<string | null>(null)
const words = computed(() => outWords(props.why, props.name, owner.value))

onMounted(async () => {
  owner.value = (await props.invitations.list())?.find((person) => person.role === 'owner')?.user ?? null
})
</script>

<template>
  <TextToCopyScreen v-bind="words" :text="text" data-testid="out-of-document" @leave="emit('leave')" />
</template>
