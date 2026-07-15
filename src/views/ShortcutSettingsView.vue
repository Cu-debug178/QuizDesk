<script setup lang="ts">
import { usePreferencesStore } from '../stores/preferences'

const preferences = usePreferencesStore()
</script>

<template>
  <section class="page-container route-stage">
    <span class="page-kicker">当前档案</span>
    <h1>快捷键与选项</h1>
    <p>{{ preferences.draft.optionLabels.join(' · ') }}</p>
  </section>
</template>
