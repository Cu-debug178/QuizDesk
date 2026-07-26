<script setup lang="ts">
import { AlertCircle, CheckCircle, Loader, XCircle } from 'lucide-vue-next'
import type { ImportJobDto } from '../../types/app'
import { providerLabel, stageLabel } from './importPresentation'

defineProps<{
  jobs: ImportJobDto[]
  loading: boolean
}>()

defineEmits<{
  select: [jobId: string]
}>()

function statusIcon(stage: string) {
  if (stage === 'completed') return CheckCircle
  if (stage === 'failed' || stage === 'cancelled') return XCircle
  if (stage === 'review') return AlertCircle
  return Loader
}

function statusClass(stage: string) {
  if (stage === 'completed') return 'job-completed'
  if (stage === 'failed' || stage === 'cancelled') return 'job-failed'
  if (stage === 'review') return 'job-review'
  return 'job-active'
}

function questionCount(job: ImportJobDto) {
  return job.candidates.length
}
</script>

<template>
  <div class="job-list-container">
    <div v-if="loading" class="loading">加载中...</div>

    <div v-else-if="jobs.length === 0" class="empty-state">
      暂无导入任务
    </div>

    <ul v-else class="job-list">
      <!-- 真按钮而不是带 tabindex 的 div：listitem 不是可交互角色，
           读屏器会把整卡当纯文本，Enter/Space 语义也要自己补。 -->
      <li v-for="job in jobs" :key="job.id">
        <button
          type="button"
          class="job-card"
          :class="statusClass(job.stage)"
          @click="$emit('select', job.id)"
        >
        <div class="job-header">
          <component :is="statusIcon(job.stage)" :size="18" aria-hidden="true" />
          <span class="job-stage">{{ stageLabel(job.stage) }}</span>
          <span class="job-provider">{{ providerLabel(job.provider) }}</span>
        </div>

        <div class="job-meta">
          <span>{{ questionCount(job) }} 道候选题</span>
          <span v-if="job.retryCount > 0">重试 {{ job.retryCount }} 次</span>
        </div>

        <div v-if="job.diagnostics && job.diagnostics.length > 0" class="job-diagnostics">
          {{ job.diagnostics[0] }}
        </div>

        <div class="job-progress">
          <div class="progress-bar">
            <div class="progress-fill" :style="{ width: `${job.progress}%` }" />
          </div>
          <span class="progress-text">{{ job.progress }}%</span>
        </div>
        </button>
      </li>
    </ul>
  </div>
</template>

<style scoped>
.job-list-container {
  display: flex;
  flex-direction: column;
}

.job-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.job-card {
  display: block;
  width: 100%;
  text-align: left;
  font: inherit;
  color: inherit;
  background: transparent;
  border: 1px solid var(--line);
  border-radius: 8px;
  padding: 14px;
  cursor: pointer;
  transition: border-color 0.15s, background 0.15s;
}

.job-card:hover {
  border-color: var(--green);
}

.job-card.job-completed { border-left: 3px solid var(--green); }
.job-card.job-failed { border-left: 3px solid var(--coral); }
.job-card.job-review { border-left: 3px solid var(--amber); }
.job-card.job-active { border-left: 3px solid var(--blue); }

.job-header {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 8px;
}

.job-stage {
  font-weight: 600;
  font-size: 14px;
}

.job-provider {
  font-size: 12px;
  color: var(--muted);
  margin-left: auto;
}

.job-meta {
  display: flex;
  gap: 16px;
  font-size: 13px;
  color: var(--muted);
  margin-bottom: 8px;
}

.job-diagnostics {
  font-size: 12px;
  color: var(--coral);
  background: var(--coral-soft);
  padding: 6px 10px;
  border-radius: 4px;
  margin-bottom: 8px;
}

.job-progress {
  display: flex;
  align-items: center;
  gap: 10px;
}

.progress-bar {
  flex: 1;
  height: 6px;
  background: var(--green-soft);
  border-radius: 3px;
  overflow: hidden;
}

.progress-fill {
  height: 100%;
  background: var(--green);
  border-radius: 3px;
  transition: width 0.3s;
}

.progress-text {
  font-size: 12px;
  color: var(--muted);
  min-width: 36px;
}

.loading {
  text-align: center;
  padding: 20px;
  color: var(--muted);
}

.empty-state {
  text-align: center;
  padding: 40px 20px;
  color: var(--muted);
  font-size: 15px;
}
</style>