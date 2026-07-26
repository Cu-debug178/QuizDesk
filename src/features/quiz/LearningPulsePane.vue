<script setup lang="ts">
import { computed } from 'vue'
import { CalendarClock, History, Target } from 'lucide-vue-next'
import type { Progress } from '../../types/app'
import type { SessionAttemptSummary } from '../../stores/quiz'

const props = defineProps<{
  accuracy: number | null
  streak: number
  dueReviews: number
  recentAttempts: SessionAttemptSummary[]
  mastery: { mastered: number; weak: number; mistake: number; fresh: number }
  currentProgress: Progress | null
}>()

const masteryTotal = computed(() => Object.values(props.mastery).reduce((sum, value) => sum + value, 0))
const accuracyDash = computed(() => props.accuracy ?? 0)

function formatReviewedAt(value: string | null | undefined) {
  if (!value) return '—'
  const parsed = new Date(value.includes('T') ? value : value.replace(' ', 'T'))
  if (Number.isNaN(parsed.getTime())) return value
  return new Intl.DateTimeFormat('zh-CN', {
    month: 'numeric',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  }).format(parsed)
}
</script>

<template>
  <div class="learning-pulse">
    <header class="pulse-heading">
      <div><span class="page-kicker">本场实时</span><h2>学习脉搏</h2></div>
      <Target :size="19" aria-hidden="true" />
    </header>

    <section class="pulse-overview" aria-label="本场概览">
      <div class="accuracy-ring">
        <svg viewBox="0 0 42 42" aria-hidden="true">
          <circle cx="21" cy="21" r="16" pathLength="100"></circle>
          <circle class="value" cx="21" cy="21" r="16" pathLength="100" :stroke-dasharray="`${accuracyDash} 100`"></circle>
        </svg>
        <span><strong>{{ accuracy === null ? '—' : `${accuracy}%` }}</strong><small>正确率</small></span>
      </div>
      <dl>
        <div><dt>连续正确</dt><dd>{{ streak }}</dd></div>
        <div><dt>待复习</dt><dd>{{ dueReviews }}</dd></div>
      </dl>
    </section>

    <section class="pulse-section">
      <header><History :size="15" aria-hidden="true" /><h3>最近作答</h3><span>{{ recentAttempts.length }} / 10</span></header>
      <div v-if="recentAttempts.length" class="attempt-strip" role="img" aria-label="最近十次作答结果">
        <i v-for="attempt in recentAttempts" :key="attempt.attemptId" :class="attempt.isCorrect === true ? 'correct' : attempt.isCorrect === false ? 'wrong' : 'pending'" :title="attempt.isCorrect === true ? '正确' : attempt.isCorrect === false ? '错误' : '待改判'"></i>
      </div>
      <p v-else class="pulse-empty">尚无作答</p>
    </section>

    <section class="pulse-section">
      <header><Target :size="15" aria-hidden="true" /><h3>题库掌握分布</h3><span>{{ masteryTotal }} 题</span></header>
      <div class="mastery-track" aria-hidden="true">
        <i class="mastered" :style="{ flexGrow: mastery.mastered }"></i>
        <i class="weak" :style="{ flexGrow: mastery.weak }"></i>
        <i class="mistake" :style="{ flexGrow: mastery.mistake }"></i>
        <i class="fresh" :style="{ flexGrow: mastery.fresh }"></i>
      </div>
      <dl class="mastery-legend">
        <div><dt>掌握</dt><dd>{{ mastery.mastered }}</dd></div>
        <div><dt>不熟</dt><dd>{{ mastery.weak }}</dd></div>
        <div><dt>错题</dt><dd>{{ mastery.mistake }}</dd></div>
        <div><dt>未学习</dt><dd>{{ mastery.fresh }}</dd></div>
      </dl>
    </section>

    <section class="pulse-section current-history">
      <header><CalendarClock :size="15" aria-hidden="true" /><h3>当前题记录</h3></header>
      <dl>
        <div><dt>累计作答</dt><dd>{{ currentProgress?.attempts ?? 0 }}</dd></div>
        <div><dt>连续正确</dt><dd>{{ currentProgress?.consecutiveCorrect ?? 0 }}</dd></div>
        <div class="reviewed-at"><dt>最近复习</dt><dd>{{ formatReviewedAt(currentProgress?.lastReviewedAt) }}</dd></div>
      </dl>
    </section>
  </div>
</template>
