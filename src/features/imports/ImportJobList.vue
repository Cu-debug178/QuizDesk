<script setup lang="ts">
import { AlertCircle, CheckCircle, Loader, XCircle } from 'lucide-vue-next'
import type { ImportJobDto } from '../../types/app'

defineProps<{
  jobs: ImportJobDto[]
  loading: boolean
}>()

defineEmits<{
  select: [jobId: string]
}>()

function stageLabel(stage: string) {
  const map: Record<string, string> = {
    queued: '排队中',
    authenticating: '登录中',
    discovering: '发现来源',
    fetching: '获取数据',
    parsing: '解析题目',
    review: '等待审核',
    importing: '导入中',
    completed: '已完成',
    failed: '失败',
    cancelling: '取消中',
    cancelled: '已取消',
  }
  return map[stage] ?? stage
}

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

    <div v-else class="job-list" role="list">
      <div
        v-for="job in jobs"
        :key="job.id"
        class="job-card"
        :class="statusClass(job.stage)"
        role="listitem"
        tabindex="0"
        @click="$emit('select', job.id)"
        @keydown.enter="$emit('select', job.id)"
        @keydown.space.prevent="$emit('select', job.id)"
      >
        <div class="job-header">
          <component :is="statusIcon(job.stage)" :size="18" aria-hidden="true" />
          <span class="job-stage">{{ stageLabel(job.stage) }}</span>
          <span class="job-provider">{{ job.provider ?? 'chaoxing' }}</span>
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
      </div>
    </div>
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
}

.job-card {
  border: 1px solid var(--border-color, #e0e0e0);
  border-radius: 8px;
  padding: 14px;
  cursor: pointer;
  transition: border-color 0.15s, background 0.15s;
}

.job-card:hover,
.job-card:focus-visible {
  border-color: var(--accent-color, #1976d2);
  outline: none;
}

.job-card.job-completed { border-left: 3px solid #2e7d32; }
.job-card.job-failed { border-left: 3px solid #c62828; }
.job-card.job-review { border-left: 3px solid #e65100; }
.job-card.job-active { border-left: 3px solid #1976d2; }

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
  color: #6b7280;
  margin-left: auto;
}

.job-meta {
  display: flex;
  gap: 16px;
  font-size: 13px;
  color: #6b7280;
  margin-bottom: 8px;
}

.job-diagnostics {
  font-size: 12px;
  color: #c62828;
  background: #fef5f5;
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
  background: #f3f4f6;
  border-radius: 3px;
  overflow: hidden;
}

.progress-fill {
  height: 100%;
  background: var(--accent-color, #1976d2);
  border-radius: 3px;
  transition: width 0.3s;
}

.progress-text {
  font-size: 12px;
  color: #6b7280;
  min-width: 36px;
}

.loading {
  text-align: center;
  padding: 20px;
  color: #6b7280;
}

.empty-state {
  text-align: center;
  padding: 40px 20px;
  color: #6b7280;
  font-size: 15px;
}
</style>