<script setup lang="ts">
import { computed, onMounted } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useQuizStore } from '../stores/quiz'
import { useWorkspaceStore } from '../stores/workspace'

const route = useRoute()
const router = useRouter()
const quiz = useQuizStore()
const workspace = useWorkspaceStore()
const bank = computed(() => workspace.bankById.get(quiz.sessionBankId))

onMounted(() => {
  if (quiz.sessionId !== String(route.params.sessionId) && !quiz.restoreActiveSession()) {
    void router.replace('/subjects')
  }
})
</script>

<template>
  <section class="page-container route-stage">
    <span class="page-kicker">{{ bank?.name }}</span>
    <h1>刷题工作区</h1>
    <p>{{ quiz.sessionSourceNames.join(' · ') }}</p>
  </section>
</template>
