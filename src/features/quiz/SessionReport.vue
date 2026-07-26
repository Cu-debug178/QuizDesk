<script setup lang="ts">
import { ArrowLeft, RefreshCw } from 'lucide-vue-next'
import type { SessionReport as SessionReportData } from '../../types/app'

defineProps<{ report: SessionReportData }>()
const emit = defineEmits<{ restart: []; leave: [] }>()

function formatDuration(elapsedMs: number) {
  const seconds = Math.round(elapsedMs / 1000)
  return seconds < 60 ? `${seconds} 秒` : `${Math.floor(seconds / 60)} 分 ${seconds % 60} 秒`
}
</script>

<template>
  <section class="focus-session-report">
    <div class="report-ring" aria-hidden="true">
      <svg viewBox="0 0 48 48">
        <circle cx="24" cy="24" r="19" pathLength="100"></circle>
        <circle class="value" cx="24" cy="24" r="19" pathLength="100" :stroke-dasharray="`${report.accuracy} 100`"></circle>
      </svg>
      <strong>{{ report.accuracy }}%</strong>
    </div>
    <span class="page-kicker">本组已完成</span>
    <h2>{{ report.correct }} 题正确</h2>
    <dl>
      <div><dt>题目</dt><dd>{{ report.questionCount }}</dd></div>
      <div><dt>作答</dt><dd>{{ report.attempts }}</dd></div>
      <div><dt>错误</dt><dd>{{ report.wrong }}</dd></div>
      <div><dt>用时</dt><dd>{{ formatDuration(report.elapsedMs) }}</dd></div>
    </dl>
    <div class="report-actions">
      <button type="button" @click="emit('leave')"><ArrowLeft :size="16" aria-hidden="true" />返回题库</button>
      <button class="primary-action" type="button" @click="emit('restart')"><RefreshCw :size="16" aria-hidden="true" />再练一组</button>
    </div>
  </section>
</template>
