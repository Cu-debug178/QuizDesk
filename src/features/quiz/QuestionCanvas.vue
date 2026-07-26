<script setup lang="ts">
import { nextTick, ref, watch } from 'vue'
import {
  ArrowLeft,
  ArrowRight,
  Check,
  CheckCircle2,
  CircleHelp,
  Eye,
  X,
  XCircle,
} from 'lucide-vue-next'
import type { ActionId } from '../shortcuts/actionRegistry'
import type { ProgressStatus, Question } from '../../types/app'
import OptionList from './OptionList.vue'

const props = defineProps<{
  question: Question
  position: number
  total: number
  optionOrder: string[]
  optionLabels: string[]
  selectedKeys: string[]
  textAnswer: string
  revealed: boolean
  result: boolean | null
  submitting: boolean
  keyBindings: Partial<Record<ActionId, string[]>>
}>()

const emit = defineEmits<{
  'update:textAnswer': [value: string]
  select: [canonicalKey: string]
  submit: []
  reveal: []
  next: []
  previous: []
  grade: [isCorrect: boolean]
  status: [status: ProgressStatus]
}>()

const answerPanel = ref<HTMLElement | null>(null)

// 键盘流答题时选项常在视口外：回答判定后把结果面板滚进来，
// 否则按下选项键后画面毫无反馈，用户不知道答对与否。
watch(
  () => props.revealed,
  async (revealed) => {
    if (!revealed) return
    await nextTick()
    answerPanel.value?.scrollIntoView({ block: 'nearest', behavior: 'smooth' })
  },
)

function shortcutHint(actionId: ActionId) {
  return props.keyBindings[actionId]?.[0] ?? ''
}
</script>

<template>
  <div class="question-canvas">
    <div class="question-progress-line" aria-hidden="true">
      <span :style="{ width: `${Math.round(((position + 1) / total) * 100)}%` }"></span>
    </div>

    <article class="question-sheet">
      <header class="question-meta-row">
        <div class="question-tags">
          <span>{{ question.source }}</span>
          <span>{{ question.typeLabel }}</span>
          <span v-if="question.answerStatus === 'student_marked_unverified'" class="warning">答案待核验</span>
          <span v-if="question.answerStatus === 'missing'" class="danger">缺少官方答案</span>
        </div>
        <strong>{{ position + 1 }} / {{ total }}</strong>
      </header>

      <pre class="focus-question-stem">{{ question.stem }}</pre>

      <OptionList
        v-if="question.options.length"
        :options="question.options"
        :option-order="optionOrder"
        :option-labels="optionLabels"
        :selected-keys="selectedKeys"
        :correct-answer="question.answer"
        :question-type="question.questionType"
        :revealed="revealed"
        :disabled="submitting"
        @select="emit('select', $event)"
      />

      <div v-else class="focus-fill-answer">
        <label for="fill-answer">你的答案</label>
        <textarea
          id="fill-answer"
          :value="textAnswer"
          :disabled="revealed || submitting"
          rows="4"
          placeholder="输入答案"
          @input="emit('update:textAnswer', ($event.target as HTMLTextAreaElement).value)"
        ></textarea>
        <button class="primary-action" type="button" :disabled="!textAnswer.trim() || submitting || revealed" @click="emit('submit')">
          提交答案<ArrowRight :size="16" aria-hidden="true" />
        </button>
      </div>

      <section
        v-if="revealed"
        ref="answerPanel"
        :class="['focus-answer-panel', result === true ? 'correct' : result === false ? 'wrong' : 'pending']"
      >
        <div class="answer-state" role="status">
          <CheckCircle2 v-if="result === true" :size="20" aria-hidden="true" />
          <XCircle v-else-if="result === false" :size="20" aria-hidden="true" />
          <CircleHelp v-else :size="20" aria-hidden="true" />
          <strong>{{ result === true ? '回答正确' : result === false ? '回答错误' : '请手动判断' }}</strong>
        </div>
        <dl>
          <dt>参考答案</dt>
          <dd>{{ question.answer || '原资料未提供官方答案' }}</dd>
        </dl>
        <p v-if="question.analysis">{{ question.analysis }}</p>
        <div v-if="result === null || (question.questionType === 'fill_blank' && result === false)" class="manual-grade-actions">
          <button type="button" @click="emit('grade', true)"><Check :size="15" aria-hidden="true" />判为正确 <kbd v-if="shortcutHint('grade.correct')">{{ shortcutHint('grade.correct') }}</kbd></button>
          <button type="button" @click="emit('grade', false)"><X :size="15" aria-hidden="true" />判为错误 <kbd v-if="shortcutHint('grade.wrong')">{{ shortcutHint('grade.wrong') }}</kbd></button>
        </div>
      </section>
    </article>

    <footer class="question-action-bar">
      <div class="progress-actions" role="group" aria-label="学习状态">
        <button type="button" :aria-pressed="question.progress.status === 'mastered'" @click="emit('status', 'mastered')">掌握 <kbd v-if="shortcutHint('progress.mastered')">{{ shortcutHint('progress.mastered') }}</kbd></button>
        <button type="button" :aria-pressed="question.progress.status === 'weak'" @click="emit('status', 'weak')">不熟 <kbd v-if="shortcutHint('progress.weak')">{{ shortcutHint('progress.weak') }}</kbd></button>
        <button type="button" :aria-pressed="question.progress.status === 'mistake'" @click="emit('status', 'mistake')">错题 <kbd v-if="shortcutHint('progress.mistake')">{{ shortcutHint('progress.mistake') }}</kbd></button>
      </div>
      <div class="question-navigation">
        <button class="icon-button" type="button" title="上一题" :disabled="position === 0" @click="emit('previous')">
          <ArrowLeft :size="18" aria-hidden="true" />
        </button>
        <button v-if="!revealed" type="button" @click="emit('reveal')">
          <Eye :size="16" aria-hidden="true" />查看答案 <kbd v-if="shortcutHint('quiz.reveal')">{{ shortcutHint('quiz.reveal') }}</kbd>
        </button>
        <button class="next-question-action" type="button" :disabled="submitting || (position === total - 1 && !revealed)" @click="emit('next')">
          {{ position === total - 1 ? '完成本组' : '下一题' }}
          <CheckCircle2 v-if="position === total - 1" :size="16" aria-hidden="true" />
          <ArrowRight v-else :size="16" aria-hidden="true" />
        </button>
      </div>
    </footer>
  </div>
</template>
