<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { BarChart3, ListFilter } from 'lucide-vue-next'
import LearningPulsePane from '../features/quiz/LearningPulsePane.vue'
import QuestionCanvas from '../features/quiz/QuestionCanvas.vue'
import QuizComposerDrawer from '../features/quiz/QuizComposerDrawer.vue'
import ResizableSplitPane from '../features/quiz/ResizableSplitPane.vue'
import SessionReport from '../features/quiz/SessionReport.vue'
import { canonicalKeyAt } from '../features/quiz/optionPresentation'
import type { QuizComposerCriteria } from '../features/quiz/questionFilter'
import type { ActionId } from '../features/shortcuts/actionRegistry'
import { installKeyboardDispatcher } from '../features/shortcuts/keyboardDispatcher'
import { useResolvedBindings } from '../features/shortcuts/useResolvedBindings'
import { usePreferencesStore } from '../stores/preferences'
import { useQuizStore } from '../stores/quiz'
import { useWorkspaceStore } from '../stores/workspace'

const route = useRoute()
const router = useRouter()
const workspace = useWorkspaceStore()
const preferences = usePreferencesStore()
const quiz = useQuizStore()
const composerOpen = ref(false)
const composer = ref<InstanceType<typeof QuizComposerDrawer> | null>(null)
const composerButton = ref<HTMLElement | null>(null)
const splitPane = ref<InstanceType<typeof ResizableSplitPane> | null>(null)
const statsOverlayOpen = computed(() => splitPane.value?.overlayOpen ?? false)
let removeKeyboardDispatcher: (() => void) | undefined

const bank = computed(() => workspace.bankById.get(quiz.sessionBankId) ?? null)
const subject = computed(() => bank.value ? workspace.subjectById.get(bank.value.subjectId) ?? null : null)
const bankQuestions = computed(() => bank.value ? workspace.questionsForBank(bank.value.id) : [])
const bankSourceIds = computed(() => new Set(bankQuestions.value.flatMap(({ sourceFileIds }) => sourceFileIds)))
const bankSources = computed(() => workspace.sources.filter((source) => bankSourceIds.value.has(source.id) && source.questionCount > 0))
const mastery = computed(() => {
  const counts = { mastered: 0, weak: 0, mistake: 0, fresh: 0 }
  for (const question of bankQuestions.value) {
    if (question.progress.status === 'mastered') counts.mastered += 1
    else if (question.progress.status === 'weak') counts.weak += 1
    else if (question.progress.status === 'mistake') counts.mistake += 1
    else counts.fresh += 1
  }
  return counts
})

const resolvedBindings = useResolvedBindings()

function shortcutHint(actionId: ActionId) {
  return resolvedBindings.value[actionId]?.[0] ?? ''
}

function openComposer(source?: Event | HTMLElement) {
  const eventTarget = source instanceof Event ? source.currentTarget : source
  const trigger = eventTarget instanceof HTMLElement ? eventTarget : composerButton.value
  composer.value?.rememberTrigger(trigger ?? undefined)
  composerOpen.value = true
}

function closeComposer() {
  composerOpen.value = false
}

async function startComposer(criteria: QuizComposerCriteria) {
  try {
    const session = await quiz.startQuiz(criteria)
    composerOpen.value = false
    await router.replace(`/quiz/${session.id}`)
  } catch {
    // The drawer remains open and the store exposes the actionable error.
  }
}

function dispatchAction(actionId: ActionId) {
  if (actionId.startsWith('answer.option.')) {
    const displayIndex = Number(actionId.slice('answer.option.'.length)) - 1
    if (displayIndex < quiz.currentOptionOrder.length) {
      void quiz.selectOption(canonicalKeyAt(quiz.currentOptionOrder, displayIndex))
    }
    return
  }
  switch (actionId) {
    case 'quiz.primary':
      if (quiz.revealed) void quiz.next()
      else void quiz.submit()
      break
    case 'quiz.next':
      void quiz.next()
      break
    case 'quiz.previous':
      void quiz.previous()
      break
    case 'quiz.reveal':
      quiz.reveal()
      break
    case 'grade.correct':
      if (quiz.revealed) void quiz.submit(true)
      break
    case 'grade.wrong':
      if (quiz.revealed) void quiz.submit(false)
      break
    case 'progress.mastered':
      void quiz.setStatus('mastered')
      break
    case 'progress.weak':
      void quiz.setStatus('weak')
      break
    case 'progress.mistake':
      void quiz.setStatus('mistake')
      break
    case 'quiz.stats.toggle':
      preferences.setStatsVisible(!preferences.draft.statsVisible)
      break
    case 'quiz.composer.open':
      openComposer()
      break
  }
}

function leaveQuiz() {
  void router.push(subject.value ? `/subjects/${subject.value.id}` : '/subjects')
}

// 用 watch 而不是只在 onMounted 里检查一次：/quiz/:sessionId 之间跳转
// （浏览器前进后退、过期深链）会复用同一个组件实例，必须重新校验。
watch(
  () => route.params.sessionId,
  (raw) => {
    // 离开 /quiz 路由时参数变 undefined，此时组件即将卸载，不要误判重定向。
    if (raw === undefined) return
    const routeSessionId = String(raw)
    if (quiz.sessionId === routeSessionId) return
    const restored = quiz.restoreActiveSession()
    if (!restored || quiz.sessionId !== routeSessionId) {
      void router.replace('/subjects')
    }
  },
  { immediate: true },
)

onMounted(() => {
  removeKeyboardDispatcher = installKeyboardDispatcher({
    getContext: () =>
      composerOpen.value || statsOverlayOpen.value
        ? 'overlay'
        : quiz.revealed
          ? 'quiz-revealed'
          : 'quiz-answering',
    getBindings: () => resolvedBindings.value,
    dispatch: dispatchAction,
    closeTopOverlay: () => {
      if (composerOpen.value) {
        closeComposer()
        return true
      }
      if (statsOverlayOpen.value) {
        preferences.setStatsVisible(false)
        return true
      }
      return false
    },
  })
})

onBeforeUnmount(() => {
  removeKeyboardDispatcher?.()
  quiz.cancelPendingAdvance()
})

watch(() => quiz.currentQuestion?.id, async () => {
  await nextTick()
  if (quiz.currentQuestion?.questionType === 'fill_blank' && !quiz.revealed) {
    document.querySelector<HTMLTextAreaElement>('#fill-answer')?.focus()
  }
})
</script>

<template>
  <section class="quiz-route">
    <header class="quiz-toolbar">
      <div class="quiz-context">
        <span>{{ subject?.name }} / {{ bank?.name }}</span>
        <strong>{{ quiz.sessionSourceNames.join(' · ') }}</strong>
      </div>
      <div class="quiz-profile">{{ workspace.activeProfile?.name }}</div>
      <div class="quiz-toolbar-actions">
        <!-- aria-label/title 不能省：窄屏样式会隐藏 span 文本，图标又是 aria-hidden -->
        <button type="button" aria-label="统计" title="统计" :aria-pressed="preferences.draft.statsVisible" @click="preferences.setStatsVisible(!preferences.draft.statsVisible)">
          <BarChart3 :size="16" aria-hidden="true" /><span>统计</span><kbd v-if="shortcutHint('quiz.stats.toggle')">{{ shortcutHint('quiz.stats.toggle') }}</kbd>
        </button>
        <button ref="composerButton" type="button" aria-label="自定义组题" title="自定义组题" @click="openComposer($event)">
          <ListFilter :size="16" aria-hidden="true" /><span>自定义组题</span><kbd v-if="shortcutHint('quiz.composer.open')">{{ shortcutHint('quiz.composer.open') }}</kbd>
        </button>
      </div>
    </header>

    <p v-if="quiz.error" class="quiz-error" role="alert">{{ quiz.error }}</p>

    <ResizableSplitPane
      ref="splitPane"
      :ratio="preferences.draft.statsRatio"
      :visible="preferences.draft.statsVisible"
      @update:ratio="preferences.setStatsRatio"
      @update:visible="preferences.setStatsVisible"
    >
      <template #primary>
        <SessionReport
          v-if="quiz.sessionReport"
          :report="quiz.sessionReport"
          @leave="leaveQuiz"
          @restart="openComposer()"
        />
        <QuestionCanvas
          v-else-if="quiz.currentQuestion"
          :question="quiz.currentQuestion"
          :position="quiz.currentIndex"
          :total="quiz.quizQuestions.length"
          :option-order="quiz.currentOptionOrder"
          :option-labels="preferences.draft.optionLabels"
          :selected-keys="quiz.selected"
          :text-answer="quiz.textAnswer"
          :revealed="quiz.revealed"
          :result="quiz.result"
          :submitting="quiz.submitting"
          :key-bindings="resolvedBindings"
          @update:text-answer="quiz.textAnswer = $event"
          @select="quiz.selectOption"
          @submit="quiz.submit()"
          @reveal="quiz.reveal"
          @next="quiz.next"
          @previous="quiz.previous"
          @grade="quiz.submit"
          @status="quiz.setStatus"
        />
        <div v-else class="quiz-route-empty">正在恢复场次</div>
      </template>

      <template #stats>
        <LearningPulsePane
          :accuracy="quiz.sessionAccuracy"
          :streak="quiz.consecutiveCorrect"
          :due-reviews="workspace.stats?.dueReviews ?? 0"
          :recent-attempts="quiz.recentAttempts"
          :mastery="mastery"
          :current-progress="quiz.currentQuestion?.progress ?? null"
        />
      </template>
    </ResizableSplitPane>

    <QuizComposerDrawer
      ref="composer"
      :bank-id="bank?.id ?? ''"
      :open="composerOpen"
      :sources="bankSources"
      :questions="bankQuestions"
      :default-shuffle-options="preferences.draft.shuffleOptions"
      @close="closeComposer"
      @start="startComposer"
    />
  </section>
</template>
