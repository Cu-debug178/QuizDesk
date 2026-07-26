<script setup lang="ts">
import { computed } from 'vue'
import { useRouter } from 'vue-router'
import { ArrowRight, Clock3, Plus } from 'lucide-vue-next'
import SubjectCard from '../features/subjects/SubjectCard.vue'
import { useWorkspaceStore } from '../stores/workspace'

const workspace = useWorkspaceStore()
const router = useRouter()
const totalQuestions = computed(() => workspace.subjectOverviews
  .reduce((sum, subject) => sum + subject.questionCount, 0))
const activeBank = computed(() => workspace.activeSession
  ? workspace.bankById.get(workspace.activeSession.bankId)
  : null)

function openSubject(subjectId: string) {
  void router.push(`/subjects/${subjectId}`)
}
</script>

<template>
  <section class="page-container subjects-page">
    <header class="page-heading subjects-heading">
      <div>
        <span class="page-kicker">{{ workspace.activeProfile?.name }}</span>
        <h1>选择今天要学习的学科</h1>
      </div>
      <p>{{ workspace.subjectOverviews.length }} 个学科 · {{ totalQuestions }} 道题</p>
    </header>

    <RouterLink
      v-if="workspace.activeSession"
      class="continue-session"
      :to="`/quiz/${workspace.activeSession.id}`"
    >
      <Clock3 :size="19" aria-hidden="true" />
      <span>
        <small>继续上次练习</small>
        <strong>{{ activeBank?.name ?? '未完成场次' }}</strong>
      </span>
      <span class="continue-position">
        {{ workspace.activeSession.currentPosition + 1 }} / {{ workspace.activeSession.questions.length }}
      </span>
      <ArrowRight :size="18" aria-hidden="true" />
    </RouterLink>

    <div class="subject-grid" role="list" aria-label="学科列表">
      <SubjectCard
        v-for="subject in workspace.subjectOverviews"
        :key="subject.id"
        :subject="subject"
        @open="openSubject"
      />
      <button class="new-subject-control" type="button" disabled>
        <Plus :size="20" aria-hidden="true" />
        <span>新建学科</span>
      </button>
    </div>
  </section>
</template>
