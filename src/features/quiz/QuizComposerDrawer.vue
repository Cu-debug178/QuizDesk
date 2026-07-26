<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { Check, Play, Search, X } from 'lucide-vue-next'
import type { Question, QuizMode, SourceSummary } from '../../types/app'
import { filterQuestions, questionHaystack } from './questionFilter'
import type { QuizComposerCriteria } from './questionFilter'

const props = defineProps<{
  bankId: string
  open: boolean
  sources: SourceSummary[]
  questions: Question[]
  defaultShuffleOptions?: boolean
}>()

const emit = defineEmits<{
  close: []
  start: [criteria: QuizComposerCriteria]
}>()

const heading = ref<HTMLElement | null>(null)
const trigger = ref<HTMLElement | null>(null)
const sourceSearch = ref('')
const selectedSourceIds = ref<string[]>([])
const selectedTypeLabels = ref<string[]>([])
const mode = ref<QuizMode>('quiz')
const keyword = ref('')
const drawCount = ref(20)
const randomQuestions = ref(false)
const shuffleOptions = ref(false)

const availableSources = computed(() => props.sources.filter(({ questionCount }) => questionCount > 0))
const filteredSources = computed(() => {
  const needle = sourceSearch.value.trim().toLocaleLowerCase()
  if (!needle) return availableSources.value
  return availableSources.value.filter((source) => source.originalName.toLocaleLowerCase().includes(needle))
})
const typeLabels = computed(() => [...new Set(props.questions.map(({ typeLabel }) => typeLabel))])
// 检索文本只随题库变化重建一次；否则每敲一个字都要为全部题目
// 重新拼接选项文本并 toLowerCase 一遍。
const haystacks = computed(() => new Map(props.questions.map((q) => [q.id, questionHaystack(q)])))
const matchingCount = computed(() => filterQuestions(props.questions, {
  bankId: props.bankId,
  sourceFileIds: selectedSourceIds.value,
  typeLabels: selectedTypeLabels.value,
  keyword: keyword.value,
  mode: mode.value,
}, haystacks.value).length)
const canStart = computed(() => selectedSourceIds.value.length > 0 && matchingCount.value > 0)
const sourceMessage = computed(() => {
  if (!selectedSourceIds.value.length) return '至少选择一个来源'
  if (!matchingCount.value) return '当前条件没有匹配题目'
  return `将抽取 ${Math.min(Math.max(1, drawCount.value || 1), matchingCount.value)} 道题`
})

function rememberTrigger(source?: Event | HTMLElement) {
  const target = source instanceof HTMLElement ? source : source?.currentTarget
  if (target instanceof HTMLElement) trigger.value = target
}

function resetDraft() {
  sourceSearch.value = ''
  selectedSourceIds.value = availableSources.value.map(({ id }) => id)
  selectedTypeLabels.value = []
  mode.value = 'quiz'
  keyword.value = ''
  drawCount.value = Math.min(20, Math.max(1, props.questions.length))
  randomQuestions.value = false
  shuffleOptions.value = props.defaultShuffleOptions ?? false
}

function close() {
  emit('close')
  nextTick(() => trigger.value?.focus())
}

function clearSources() {
  selectedSourceIds.value = []
}

function selectAllSources() {
  selectedSourceIds.value = availableSources.value.map(({ id }) => id)
}

function toggleType(typeLabel: string) {
  selectedTypeLabels.value = selectedTypeLabels.value.includes(typeLabel)
    ? selectedTypeLabels.value.filter((value) => value !== typeLabel)
    : [...selectedTypeLabels.value, typeLabel]
}

function start() {
  if (!canStart.value) return
  emit('start', {
    bankId: props.bankId,
    sourceFileIds: [...selectedSourceIds.value],
    typeLabels: [...selectedTypeLabels.value],
    keyword: keyword.value,
    mode: mode.value,
    drawCount: Math.max(1, Number(drawCount.value) || 1),
    randomQuestions: randomQuestions.value,
    shuffleOptions: shuffleOptions.value,
  })
}

function trapFocus(event: KeyboardEvent) {
  if (event.key === 'Escape') {
    event.preventDefault()
    close()
    return
  }
  if (event.key !== 'Tab') return
  const dialog = (event.currentTarget as HTMLElement)
  const focusable = [...dialog.querySelectorAll<HTMLElement>('button:not(:disabled), input:not(:disabled), select:not(:disabled), [tabindex]:not([tabindex="-1"])')]
  if (!focusable.length) return
  const first = focusable[0]!
  const last = focusable[focusable.length - 1]!
  if (event.shiftKey && (document.activeElement === first || document.activeElement === heading.value)) {
    event.preventDefault()
    last.focus()
  } else if (!event.shiftKey && document.activeElement === last) {
    event.preventDefault()
    first.focus()
  }
}

watch(() => props.open, (open) => {
  if (open) {
    resetDraft()
    nextTick(() => heading.value?.focus())
  }
})

defineExpose({ rememberTrigger })
</script>

<template>
  <Teleport to="body">
    <div v-if="open" class="drawer-backdrop" @click.self="close">
      <section
        class="composer-drawer"
        role="dialog"
        aria-modal="true"
        aria-labelledby="composer-title"
        tabindex="-1"
        @keydown="trapFocus"
      >
        <header class="drawer-header">
          <div>
            <span class="page-kicker">当前题库</span>
            <h2 id="composer-title" ref="heading" tabindex="-1">自定义组题</h2>
          </div>
          <button class="icon-button" type="button" title="关闭" @click="close">
            <X :size="18" aria-hidden="true" />
          </button>
        </header>

        <div class="drawer-body">
          <section class="composer-section" aria-labelledby="composer-sources-title">
            <div class="composer-section-heading">
              <div><span class="page-kicker">范围</span><h3 id="composer-sources-title">来源文件</h3></div>
              <span>{{ selectedSourceIds.length }} / {{ availableSources.length }}</span>
            </div>
            <div class="source-toolbar">
              <label class="drawer-search">
                <Search :size="15" aria-hidden="true" />
                <span class="sr-only">搜索来源</span>
                <input v-model="sourceSearch" placeholder="搜索来源" />
              </label>
              <button type="button" @click="selectAllSources">全选</button>
              <button type="button" @click="clearSources">清空来源</button>
            </div>
            <p class="selection-count">已选择 {{ selectedSourceIds.length }} 个来源</p>
            <div class="source-list">
              <label v-for="source in filteredSources" :key="source.id" class="source-option">
                <input v-model="selectedSourceIds" type="checkbox" :value="source.id" />
                <span class="source-option-copy">
                  <strong>{{ source.originalName }}</strong>
                  <small>{{ source.sourceType.toUpperCase() }} · {{ source.questionCount }} 题</small>
                </span>
                <Check v-if="selectedSourceIds.includes(source.id)" :size="15" aria-hidden="true" />
              </label>
              <p v-if="!filteredSources.length" class="drawer-empty">没有匹配的来源</p>
            </div>
          </section>

          <section class="composer-section" aria-labelledby="composer-filters-title">
            <div class="composer-section-heading">
              <div><span class="page-kicker">细化</span><h3 id="composer-filters-title">题型与关键词</h3></div>
            </div>
            <div class="mode-segment" role="group" aria-label="刷题模式">
              <button v-for="item in [['quiz', '测验'], ['study', '学习'], ['mistakes', '错题']] as const" :key="item[0]" type="button" :aria-pressed="mode === item[0]" :class="{ active: mode === item[0] }" @click="mode = item[0]">
                {{ item[1] }}
              </button>
            </div>
            <div class="type-filter-list">
              <button v-for="typeLabel in typeLabels" :key="typeLabel" type="button" :aria-pressed="selectedTypeLabels.includes(typeLabel)" :class="{ active: selectedTypeLabels.includes(typeLabel) }" @click="toggleType(typeLabel)">
                {{ typeLabel }}
              </button>
            </div>
            <label class="drawer-field">
              <span>关键词</span>
              <input v-model="keyword" placeholder="题干、选项或来源" />
            </label>
          </section>

          <section class="composer-section composer-options" aria-labelledby="composer-options-title">
            <div class="composer-section-heading">
              <div><span class="page-kicker">生成</span><h3 id="composer-options-title">组题方式</h3></div>
            </div>
            <label class="draw-count-field"><span>题目数量</span><input v-model.number="drawCount" type="number" min="1" :max="Math.max(1, matchingCount)" /></label>
            <label class="drawer-check"><input v-model="randomQuestions" type="checkbox" />随机题目顺序</label>
            <label class="drawer-check"><input v-model="shuffleOptions" type="checkbox" />随机选项顺序</label>
            <p class="composer-result" :class="{ warning: !canStart }">{{ sourceMessage }}</p>
          </section>
        </div>

        <footer class="drawer-footer">
          <button type="button" @click="close">取消</button>
          <button class="primary-action" type="button" :disabled="!canStart" @click="start">
            开始本组<Play :size="15" aria-hidden="true" />
          </button>
        </footer>
      </section>
    </div>
  </Teleport>
</template>
