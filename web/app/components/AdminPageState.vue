<script setup lang="ts">
// What a server settings page shows instead of itself (UX-141): a busy line while it loads, and the error, said at once,
// when loading failed. Each page puts it right after its own content, as `v-else`: before this, Typesetting, Security
// and AI showed an empty page when loading failed (their error lived in the footer of the content that never came) and
// nothing at all while they loaded.
import { useI18n } from '~/lib/i18n'

const { t } = useI18n()

defineProps<{ loading: boolean; error: string }>()
</script>

<template>
  <!-- the status region is there before its words (UX-90): only what it says changes -->
  <p class="busy" role="status">{{ loading ? t('Loading…') : '' }}</p>
  <p v-if="!loading && error" class="error" role="alert">{{ error }}</p>
</template>

<style scoped>
.busy {
  color: var(--muted);
  font-size: 13px;
}
.error {
  margin: 8px 0;
  font-size: 13px;
  color: var(--bad-text);
}
</style>
