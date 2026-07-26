<script setup lang="ts">
import { computed, ref } from 'vue'
import { AlertTriangle, Check, X, ChevronDown, ChevronRight } from 'lucide-vue-next'
import type { ImportCandidateDto } from '../../types/app'

const props = defineProps<{
  candidates: ImportCandidateDto[]
  acceptedCount: number
  rejectedCount: number
  pendingCount: number
}>()

const emit = defineEmits<{
  toggle: [candidateId: string]
  acceptAll: []
  rejectAll: []
}>()

const expanded = ref<Set<string>>(new Set())

function toggleExpand(candidateId: string) {
  if (expanded.value.has(candidateId)) {
    expanded.value.delete(candidateId)
  } else {
    expanded.value.add(candidateId)
  }
}

function decisionLabel(decision: string) {
  if (decision === 'accepted') return '已接受'
  if (decision === 'rejected') return '已拒绝'
  return '待处理'
}

function decisionClass(decision: string) {
  if (decision === 'accepted') return 'decision-accepted'
  if (decision === 'rejected') return 'decision-rejected'
  return 'decision-pending'
}

function confidenceLabel(confidence: string) {
  if (confidence === 'official') return '官方答案'
  if (confidence === 'student_marked_unverified') return '学生标记'
  return '缺少答案'
}

function confidenceClass(confidence: string) {
  if (confidence === 'official') return 'confidence-official'
  if (confidence === 'student_marked_unverified') return 'confidence-student'
  return 'confidence-missing'
}

function typeLabel(questionType: string) {
  const map: Record<string, string> = {
    single_choice: '单选',
    multiple_choice: '多选',
    true_false: '判断',
    fill_blank: '填空',
  }
  return map[questionType] ?? questionType
}
</script>

<template>
  <div class="review-toolbar">
    <div class="review-summary">
      <span class="summary-item accepted">{{ acceptedCount }} 接受</span>
      <span class="summary-item rejected">{{ rejectedCount }} 拒绝</span>
      <span class="summary-item pending">{{ pendingCount }} 待处理</span>
    </div>
    <div class="review-actions">
      <button type="button" class="secondary-action" @click="emit('acceptAll')">全部接受</button>
      <button type="button" class="secondary-action" @click="emit('rejectAll')">全部拒绝</button>
    </div>
  </div>

  <div class="candidate-list" role="list">
    <div
      v-for="candidate in candidates"
      :key="candidate.id"
      class="candidate-card"
      :class="decisionClass(candidate.decision)"
      role="listitem"
    >
      <div class="candidate-header" @click="toggleExpand(candidate.id)" @keydown.enter="toggleExpand(candidate.id)" @keydown.space.prevent="toggleExpand(candidate.id)" tabindex="0" role="button" :aria-expanded="expanded.has(candidate.id)">
        <button
          type="button"
          class="decision-toggle"
          :class="decisionClass(candidate.decision)"
          @click.stop="emit('toggle', candidate.id)"
          @keydown.enter.stop="emit('toggle', candidate.id)"
          @keydown.space.stop.prevent="emit('toggle', candidate.id)"
          :aria-label="`切换题目 ${candidate.ordinal + 1} 的接受状态`"
        >
          <Check v-if="candidate.decision === 'accepted'" :size="15" aria-hidden="true" />
          <X v-else-if="candidate.decision === 'rejected'" :size="15" aria-hidden="true" />
          <span v-else class="pending-dot" />
        </button>

        <span class="candidate-ordinal">#{{ candidate.ordinal + 1 }}</span>
        <span class="candidate-type">{{ typeLabel(candidate.questionType) }}</span>
        <span class="candidate-stem">{{ candidate.stem }}</span>

        <span v-if="!candidate.supported" class="badge unsupported">不支持</span>
        <span v-if="candidate.duplicateOfQuestionId" class="badge duplicate">重复</span>
        <span v-if="candidate.diagnostics.length > 0" class="badge warning">
          <AlertTriangle :size="13" aria-hidden="true" />
        </span>

        <span class="candidate-confidence" :class="confidenceClass(candidate.answerConfidence)">
          {{ confidenceLabel(candidate.answerConfidence) }}
        </span>

        <component :is="expanded.has(candidate.id) ? ChevronDown : ChevronRight" :size="16" class="expand-icon" />
      </div>

      <div v-if="expanded.has(candidate.id)" class="candidate-detail">
        <div class="detail-section">
          <h4>选项</h4>
          <ul class="option-list">
            <li v-for="(opt, idx) in candidate.options" :key="idx">
              <span class="option-label">{{ String.fromCharCode(65 + idx) }}.</span>
              {{ opt }}
            </li>
          </ul>
        </div>

        <div v-if="candidate.answer" class="detail-section">
          <h4>答案</h4>
          <code>{{ candidate.answer }}</code>
          <span class="confidence-tag" :class="confidenceClass(candidate.answerConfidence)">
            {{ confidenceLabel(candidate.answerConfidence) }}
          </span>
        </div>

        <div v-if="candidate.analysis" class="detail-section">
          <h4>解析</h4>
          <p>{{ candidate.analysis }}</p>
        </div>

        <div v-if="candidate.diagnostics.length > 0" class="detail-section diagnostics">
          <h4>诊断信息</h4>
          <ul>
            <li v-for="d in candidate.diagnostics" :key="d">{{ d }}</li>
          </ul>
        </div>

        <div v-if="candidate.duplicateOfQuestionId" class="detail-section duplicate-notice">
          <AlertTriangle :size="14" aria-hidden="true" />
          此题与已有题目重复，导入时将跳过。
        </div>
      </div>
    </div>
  </div>

  <div v-if="candidates.length === 0" class="empty-state">
    暂无候选题
  </div>
</template>

<script lang="ts">
import { ref } from 'vue'
</script>

<style scoped>
.review-toolbar {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 12px 0;
  border-bottom: 1px solid var(--border-color, #e0e0e0);
  margin-bottom: 12px;
}

.review-summary {
  display: flex;
  gap: 16px;
}

.summary-item {
  font-size: 13px;
  font-weight: 500;
}

.summary-item.accepted { color: #2e7d32; }
.summary-item.rejected { color: #c62828; }
.summary-item.pending { color: #6b7280; }

.review-actions {
  display: flex;
  gap: 8px;
}

.candidate-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.candidate-card {
  border: 1px solid var(--border-color, #e0e0e0);
  border-radius: 8px;
  overflow: hidden;
  transition: border-color 0.15s;
}

.candidate-card.decision-accepted { border-color: #2e7d32; background: #f1f8f4; }
.candidate-card.decision-rejected { border-color: #c62828; background: #fef5f5; }

.candidate-header {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px 12px;
  cursor: pointer;
  user-select: none;
}

.candidate-header:focus-visible {
  outline: 2px solid var(--accent-color, #1976d2);
  outline-offset: -2px;
}

.decision-toggle {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  border-radius: 50%;
  border: 1px solid currentColor;
  background: transparent;
  cursor: pointer;
  flex-shrink: 0;
}

.decision-toggle.decision-pending { color: #6b7280; }
.decision-toggle.decision-accepted { color: #2e7d32; background: #e8f5e9; }
.decision-toggle.decision-rejected { color: #c62828; background: #ffebee; }

.pending-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: #6b7280;
}

.candidate-ordinal {
  font-size: 12px;
  color: #6b7280;
  min-width: 28px;
}

.candidate-type {
  font-size: 12px;
  padding: 2px 6px;
  border-radius: 4px;
  background: #f3f4f6;
  color: #374151;
  flex-shrink: 0;
}

.candidate-stem {
  flex: 1;
  font-size: 14px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.badge {
  font-size: 11px;
  padding: 2px 6px;
  border-radius: 4px;
  flex-shrink: 0;
}

.badge.unsupported { background: #fff3e0; color: #e65100; }
.badge.duplicate { background: #e3f2fd; color: #1565c0; }
.badge.warning { background: #fef3c7; color: #92400e; display: flex; align-items: center; gap: 2px; }

.candidate-confidence {
  font-size: 12px;
  flex-shrink: 0;
}

.confidence-official { color: #2e7d32; }
.confidence-student { color: #e65100; }
.confidence-missing { color: #c62828; }

.expand-icon {
  flex-shrink: 0;
  color: #6b7280;
}

.candidate-detail {
  padding: 0 12px 16px;
  border-top: 1px solid var(--border-color, #e0e0e0);
  margin-top: 0;
  padding-top: 12px;
}

.detail-section {
  margin-bottom: 12px;
}

.detail-section h4 {
  font-size: 12px;
  font-weight: 600;
  color: #6b7280;
  margin: 0 0 4px;
  text-transform: uppercase;
}

.option-list {
  list-style: none;
  padding: 0;
  margin: 0;
}

.option-list li {
  font-size: 14px;
  padding: 4px 0;
}

.option-label {
  font-weight: 600;
  margin-right: 6px;
  color: #374151;
}

.detail-section code {
  font-size: 14px;
  padding: 2px 8px;
  background: #f3f4f6;
  border-radius: 4px;
}

.confidence-tag {
  font-size: 12px;
  margin-left: 8px;
  padding: 1px 6px;
  border-radius: 4px;
}

.diagnostics {
  background: #fef3c7;
  padding: 8px 12px;
  border-radius: 6px;
}

.diagnostics h4 { color: #92400e; }

.diagnostics ul {
  margin: 4px 0 0;
  padding-left: 20px;
  font-size: 13px;
  color: #92400e;
}

.duplicate-notice {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 13px;
  color: #1565c0;
  background: #e3f2fd;
  padding: 8px 12px;
  border-radius: 6px;
}

.empty-state {
  text-align: center;
  padding: 40px 20px;
  color: #6b7280;
  font-size: 15px;
}
</style>