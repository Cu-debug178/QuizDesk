<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { RouterLink, useRoute, useRouter } from 'vue-router'
import { ArrowLeft, ArrowRight, FileText, Layers3 } from 'lucide-vue-next'
import QuizComposerDrawer from '../features/quiz/QuizComposerDrawer.vue'
import type { QuizComposerCriteria } from '../features/quiz/questionFilter'
import { defaultKeyBindings, isActionId } from '../features/shortcuts/actionRegistry'
import type { ActionId } from '../features/shortcuts/actionRegistry'
import { installKeyboardDispatcher } from '../features/shortcuts/keyboardDispatcher'
import { usePreferencesStore } from '../stores/preferences'
import { useQuizStore } from '../stores/quiz'
import { useWorkspaceStore } from '../stores/workspace'

const workspace = useWorkspaceStore()
const quiz = useQuizStore()
const preferences = usePreferencesStore()
const route = useRoute()
const router = useRouter()
const subjectId = computed(() => String(route.params.subjectId ?? ''))
const subject = computed(() => workspace.subjectOverviews.find(({ id }) => id === subjectId.value) ?? null)
const banks = computed(() => workspace.banksForSubject(subjectId.value).map((bank) => {
  const questions = workspace.questionsForBank(bank.id)
  const sourceIds = new Set(questions.flatMap(({ sourceFileIds }) => sourceFileIds))
  const types = new Set(questions.map(({ typeLabel }) => typeLabel))
  return { ...bank, sourceCount: sourceIds.size, typeCount: types.size }
}))
const totalTypes = computed(() => subject.value?.typeBreakdown
  .reduce((sum, item) => sum + item.count, 0) ?? 0)
const composerOpen = ref(false)
const composerBankId = ref('')
const composerTrigger = ref<InstanceType<typeof QuizComposerDrawer> | null>(null)
const composerBank = computed(() => workspace.bankById.get(composerBankId.value) ?? null)
const composerQuestions = computed(() => composerBank.value
  ? workspace.questionsForBank(composerBank.value.id)
  : [])
const composerSourceIds = computed(() => new Set(composerQuestions.value.flatMap(({ sourceFileIds }) => sourceFileIds)))
const composerSources = computed(() => workspace.sources.filter((source) => composerSourceIds.value.has(source.id) && source.questionCount > 0))
let removeKeyboardDispatcher: (() => void) | undefined

function openComposer(bankId: string, event?: Event) {
  const eventTarget = event?.currentTarget
  const trigger = eventTarget instanceof HTMLElement
    ? eventTarget
    : document.querySelector<HTMLElement>('.bank-action')
  composerTrigger.value?.rememberTrigger(trigger ?? undefined)
  composerBankId.value = bankId
  composerOpen.value = true
}

function closeComposer() {
  composerOpen.value = false
}

async function startComposer(criteria: QuizComposerCriteria) {
  try {
    const session = await quiz.startQuiz(criteria)
    composerOpen.value = false
    await router.push(`/quiz/${session.id}`)
  } catch {
    // The store keeps the actionable error for the page-level notice.
  }
}

function resolvedBindings() {
  const overrides = Object.fromEntries(
    Object.entries(preferences.draft.keyBindings).filter(([actionId]) => isActionId(actionId)),
  ) as Partial<Record<ActionId, string[]>>
  return { ...defaultKeyBindings, ...overrides }
}

onMounted(() => {
  removeKeyboardDispatcher = installKeyboardDispatcher({
    getContext: () => composerOpen.value ? 'overlay' : 'global',
    getBindings: resolvedBindings,
    dispatch: (actionId) => {
      if (actionId === 'quiz.composer.open' && banks.value[0]) openComposer(banks.value[0].id)
    },
    closeTopOverlay: () => {
      if (!composerOpen.value) return false
      closeComposer()
      return true
    },
  })
})

onBeforeUnmount(() => removeKeyboardDispatcher?.())
</script>

<template>
  <section v-if="subject" class="page-container subject-detail-page">
    <RouterLink class="back-link" to="/subjects">
      <ArrowLeft :size="16" aria-hidden="true" />全部学科
    </RouterLink>

    <header class="subject-detail-heading" :style="{ '--subject-accent': subject.accent }">
      <span class="subject-monogram large" aria-hidden="true">{{ subject.name.slice(0, 1).toUpperCase() }}</span>
      <div>
        <span class="page-kicker">学科</span>
        <h1>{{ subject.name }}</h1>
        <p>{{ subject.description }}</p>
      </div>
      <dl>
        <div><dt>题目</dt><dd>{{ subject.questionCount }}</dd></div>
        <div><dt>来源</dt><dd>{{ subject.sourceCount }}</dd></div>
        <div><dt>题库</dt><dd>{{ subject.bankCount }}</dd></div>
      </dl>
    </header>

    <section class="detail-band type-band" aria-labelledby="type-heading">
      <div class="band-heading">
        <div><span class="page-kicker">题目构成</span><h2 id="type-heading">题型分布</h2></div>
        <strong>{{ totalTypes }} 道</strong>
      </div>
      <div class="distribution-row">
        <div class="distribution-track" aria-hidden="true">
          <i
            v-for="(item, index) in subject.typeBreakdown"
            :key="item.label"
            :class="`tone-${index % 4}`"
            :style="{ flexGrow: item.count }"
          ></i>
        </div>
        <dl class="distribution-details">
          <div v-for="item in subject.typeBreakdown" :key="item.label">
            <dt>{{ item.label }}</dt><dd>{{ item.count }}</dd>
          </div>
        </dl>
      </div>
    </section>

    <section class="detail-band" aria-labelledby="banks-heading">
      <div class="band-heading">
        <div><span class="page-kicker">学习范围</span><h2 id="banks-heading">题库</h2></div>
        <strong>{{ banks.length }} 个</strong>
      </div>
      <div class="bank-list">
        <article v-for="bank in banks" :key="bank.id" class="bank-row">
          <span class="bank-icon"><Layers3 :size="20" aria-hidden="true" /></span>
          <div class="bank-copy">
            <h3>{{ bank.name }}</h3>
            <p>{{ bank.description || '本地题库' }}</p>
          </div>
          <dl>
            <div><FileText :size="14" aria-hidden="true" /><dt>题目</dt><dd>{{ bank.questionCount }}</dd></div>
            <div><dt>来源</dt><dd>{{ bank.sourceCount }}</dd></div>
            <div><dt>题型</dt><dd>{{ bank.typeCount }}</dd></div>
          </dl>
          <button class="bank-action" type="button" @click="openComposer(bank.id, $event)">
            自定义组题<ArrowRight :size="17" aria-hidden="true" />
          </button>
        </article>
      </div>
    </section>

    <p v-if="quiz.error" class="page-error" role="alert">{{ quiz.error }}</p>

    <QuizComposerDrawer
      ref="composerTrigger"
      :bank-id="composerBank?.id ?? ''"
      :open="composerOpen"
      :sources="composerSources"
      :questions="composerQuestions"
      :default-shuffle-options="preferences.draft.shuffleOptions"
      @close="closeComposer"
      @start="startComposer"
    />
  </section>

  <section v-else class="page-container empty-route">
    <h1>未找到学科</h1>
    <RouterLink to="/subjects">返回学科主页</RouterLink>
  </section>
</template>
