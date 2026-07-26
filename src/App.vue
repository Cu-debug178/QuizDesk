<script setup lang="ts">
import { onBeforeUnmount, onMounted } from 'vue'
import { RouterView } from 'vue-router'
import { AlertCircle, Brain, RefreshCw } from 'lucide-vue-next'
import AppShell from './app/AppShell.vue'
import { usePreferencesStore } from './stores/preferences'
import { useWorkspaceStore } from './stores/workspace'

const workspace = useWorkspaceStore()
const preferences = usePreferencesStore()

function flushPreferences() {
  void preferences.flush().catch(() => undefined)
}

onMounted(async () => {
  window.addEventListener('beforeunload', flushPreferences)
  await workspace.initialize()
})

onBeforeUnmount(() => {
  window.removeEventListener('beforeunload', flushPreferences)
  flushPreferences()
})
</script>

<template>
  <div v-if="workspace.loading" class="loading-screen">
    <Brain :size="28" aria-hidden="true" />
    <span>正在准备本地题库</span>
  </div>

  <div v-else-if="workspace.error" class="error-screen">
    <AlertCircle :size="30" aria-hidden="true" />
    <h1>应用初始化失败</h1>
    <p>{{ workspace.error }}</p>
    <button class="primary-action" type="button" @click="workspace.initialize">
      <RefreshCw :size="16" aria-hidden="true" />重试
    </button>
  </div>

  <AppShell v-else>
    <RouterView />
  </AppShell>
</template>
