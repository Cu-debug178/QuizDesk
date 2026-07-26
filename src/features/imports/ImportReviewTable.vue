<script setup lang="ts">
import { ref } from 'vue'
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
      <!-- 两个并列的真按钮，而不是 role="button" 包着嵌套按钮：
           嵌套交互元素是非法 ARIA，接受/拒绝控件会被读屏器吞进展开器里。 -->
      <div class="candidate-header">
        <button
          type="button"
          class="decision-toggle"
          :class="decisionClass(candidate.decision)"
          @click="emit('toggle', candidate.id)"
          :aria-label="`切换题目 ${candidate.ordinal + 1} 的接受状态`"
        >
          <Check v-if="candidate.decision === 'accepted'" :size="15" aria-hidden="true" />
          <X v-else-if="candidate.decision === 'rejected'" :size="15" aria-hidden="true" />
          <span v-else class="pending-dot" />
        </button>

        <button
          type="button"
          class="expand-toggle"
          :aria-expanded="expanded.has(candidate.id)"
          @click="toggleExpand(candidate.id)"
        >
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

          <component :is="expanded.has(candidate.id) ? ChevronDown : ChevronRight" :size="16" class="expand-icon" aria-hidden="true" />
        </button>
      </div>

      <div v-if="expanded.has(candidate.id)" class="candidate-detail">
        <div class="detail-section">
          <h4>选项</h4>
          <ul class="option-list">
            <li v-for="(opt, idx) in candidate.options" :key="`${candidate.id}-${idx}`">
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

<style scoped>
.review-toolbar {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 12px 0;
  border-bottom: 1px solid var(--line);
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

.summary-item.accepted { color: var(--green); }
.summary-item.rejected { color: var(--coral); }
.summary-item.pending { color: var(--muted); }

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
  border: 1px solid var(--line);
  border-radius: 8px;
  overflow: hidden;
  transition: border-color 0.15s;
}

.candidate-card.decision-accepted { border-color: var(--green); background: var(--green-soft); }
.candidate-card.decision-rejected { border-color: var(--coral); background: var(--coral-soft); }

.candidate-header {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px 12px;
}

.expand-toggle {
  display: flex;
  align-items: center;
  gap: 10px;
  flex: 1;
  min-width: 0;
  padding: 0;
  border: none;
  background: transparent;
  font: inherit;
  color: inherit;
  text-align: left;
  cursor: pointer;
  user-select: none;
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

.decision-toggle.decision-pending { color: var(--muted); }
.decision-toggle.decision-accepted { color: var(--green); background: var(--green-soft); }
.decision-toggle.decision-rejected { color: var(--coral); background: var(--coral-soft); }

.pending-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--muted);
}

.candidate-ordinal {
  font-size: 12px;
  color: var(--muted);
  min-width: 28px;
}

.candidate-type {
  font-size: 12px;
  padding: 2px 6px;
  border-radius: 4px;
  background: var(--canvas);
  color: var(--ink);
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

.badge.unsupported { background: var(--amber-soft); color: var(--amber); }
.badge.duplicate { background: var(--blue-soft); color: var(--blue); }
.badge.warning { background: var(--amber-soft); color: var(--amber); display: flex; align-items: center; gap: 2px; }

.candidate-confidence {
  font-size: 12px;
  flex-shrink: 0;
}

.confidence-official { color: var(--green); }
.confidence-student { color: var(--amber); }
.confidence-missing { color: var(--coral); }

.expand-icon {
  flex-shrink: 0;
  color: var(--muted);
}

.candidate-detail {
  padding: 0 12px 16px;
  border-top: 1px solid var(--line);
  margin-top: 0;
  padding-top: 12px;
}

.detail-section {
  margin-bottom: 12px;
}

.detail-section h4 {
  font-size: 12px;
  font-weight: 600;
  color: var(--muted);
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
  color: var(--ink);
}

.detail-section code {
  font-size: 14px;
  padding: 2px 8px;
  background: var(--canvas);
  border-radius: 4px;
}

.confidence-tag {
  font-size: 12px;
  margin-left: 8px;
  padding: 1px 6px;
  border-radius: 4px;
}

.diagnostics {
  background: var(--amber-soft);
  padding: 8px 12px;
  border-radius: 6px;
}

.diagnostics h4 { color: var(--amber); }

.diagnostics ul {
  margin: 4px 0 0;
  padding-left: 20px;
  font-size: 13px;
  color: var(--amber);
}

.duplicate-notice {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 13px;
  color: var(--blue);
  background: var(--blue-soft);
  padding: 8px 12px;
  border-radius: 6px;
}

.empty-state {
  text-align: center;
  padding: 40px 20px;
  color: var(--muted);
  font-size: 15px;
}
</style>