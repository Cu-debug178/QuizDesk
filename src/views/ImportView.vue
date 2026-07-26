<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { ArrowLeft, Download, Play, Plus, RefreshCw, X } from 'lucide-vue-next'
import { useImportsStore } from '../stores/imports'
import { useWorkspaceStore } from '../stores/workspace'
import ImportJobList from '../features/imports/ImportJobList.vue'
import ImportReviewTable from '../features/imports/ImportReviewTable.vue'
import ImportWizard from '../features/imports/ImportWizard.vue'

const workspace = useWorkspaceStore()
const imports = useImportsStore()

const view = ref<'list' | 'wizard' | 'review'>('list')
const selectedJobId = ref<string | null>(null)
const committing = ref(false)

const currentBankLabel = computed(() => {
  const bankId = imports.currentJob?.bankId
  if (!bankId) return ''
  const bank = workspace.bankById.get(bankId)
  if (!bank) return bankId
  const subject = workspace.subjectById.get(bank.subjectId)
  return subject ? `${subject.name} / ${bank.name}` : bank.name
})

onMounted(async () => {
  await imports.loadJobs(workspace.activeProfileId)
})

async function selectJob(jobId: string) {
  selectedJobId.value = jobId
  await imports.loadJob(jobId)
  view.value = 'review'
}

async function onJobCreated(jobId: string) {
  selectedJobId.value = jobId
  await imports.loadJob(jobId)
  await imports.runPipeline(jobId)
  view.value = 'review'
}

function backToList() {
  view.value = 'list'
  selectedJobId.value = null
  imports.loadJobs(workspace.activeProfileId)
}

async function runPipeline() {
  if (!selectedJobId.value) return
  await imports.runPipeline(selectedJobId.value)
}

async function handleToggle(candidateId: string) {
  imports.toggleCandidate(candidateId)
}

async function commit() {
  if (!selectedJobId.value) return
  committing.value = true
  try {
    const job = imports.currentJob
    if (!job) return
    const decisions = job.candidates
      .filter((c) => c.decision !== 'pending')
      .map((c) => ({ candidateId: c.id, decision: c.decision }))
    if (decisions.length > 0) {
      await imports.updateDecisions({ jobId: job.id, decisions })
    }
    await imports.commitJob(selectedJobId.value)
    backToList()
  } finally {
    committing.value = false
  }
}

async function cancel() {
  if (!selectedJobId.value) return
  await imports.cancelJob(selectedJobId.value)
  backToList()
}

function canReview() {
  const job = imports.currentJob
  return job && job.stage === 'review'
}

function canCommit() {
  return canReview() && imports.canCommit
}
</script>

<template>
  <div class="import-view">
    <header class="view-header">
      <button v-if="view !== 'list'" type="button" class="icon-button" @click="backToList" aria-label="返回任务列表">
        <ArrowLeft :size="18" aria-hidden="true" />
      </button>
      <h1>{{ view === 'list' ? '平台导入' : view === 'wizard' ? '新建导入' : '导入预览' }}</h1>
    </header>

    <div v-if="imports.error" class="error-banner" role="alert">
      <span>{{ imports.error }}</span>
      <button type="button" @click="imports.error = ''" aria-label="关闭">
        <X :size="15" aria-hidden="true" />
      </button>
    </div>

    <!-- List view -->
    <div v-if="view === 'list'">
      <div class="import-intro">
        <p>从学习平台导入题目到本地题库。支持学习通自测、作业和考试。</p>
        <button type="button" class="primary-action" @click="view = 'wizard'">
          <Plus :size="16" aria-hidden="true" />
          新建导入
        </button>
      </div>

      <ImportJobList
        :jobs="imports.jobs"
        :loading="imports.loading"
        @select="selectJob"
      />
    </div>

    <!-- Wizard view -->
    <ImportWizard v-else-if="view === 'wizard'" @created="onJobCreated" />

    <!-- Review view -->
    <div v-else-if="view === 'review' && imports.currentJob">
      <div class="review-info">
        <div class="job-meta">
          <span>来源: {{ imports.currentJob.provider ?? '学习通' }}</span>
          <span>阶段: {{ imports.currentJob.stage }}</span>
          <span v-if="imports.currentJob.diagnostics && imports.currentJob.diagnostics.length > 0" class="diagnostic-text">
            {{ imports.currentJob.diagnostics[0] }}
          </span>
        </div>
      </div>

      <div v-if="!canReview()" class="pipeline-notice">
        <p>此任务尚未进入审核阶段，请先运行导入流水线。</p>
        <button type="button" class="primary-action" @click="runPipeline" :disabled="imports.loading">
          <Play :size="16" aria-hidden="true" />
          {{ imports.loading ? '运行中...' : '运行流水线' }}
        </button>
      </div>

      <template v-else>
        <ImportReviewTable
          :candidates="imports.candidates"
          :accepted-count="imports.acceptedCount"
          :rejected-count="imports.rejectedCount"
          :pending-count="imports.pendingCount"
          @toggle="handleToggle"
          @accept-all="imports.acceptAll()"
          @reject-all="imports.rejectAll()"
        />

        <div class="commit-bar">
          <button type="button" class="secondary-action" @click="cancel" :disabled="committing">
            <X :size="16" aria-hidden="true" />
            取消任务
          </button>

          <div class="commit-right">
            <span class="bank-label">目标题库：{{ currentBankLabel || '未指定' }}</span>

            <button
              type="button"
              class="primary-action"
              :disabled="!canCommit() || committing"
              @click="commit"
            >
              <Download v-if="!committing" :size="16" aria-hidden="true" />
              <RefreshCw v-else :size="16" aria-hidden="true" class="spin" />
              {{ committing ? '导入中...' : `导入 ${imports.acceptedCount} 题` }}
            </button>
          </div>
        </div>
      </template>
    </div>
  </div>
</template>

<style scoped>
.import-view {
  max-width: 900px;
  margin: 0 auto;
  padding: 24px;
}

.view-header {
  display: flex;
  align-items: center;
  gap: 12px;
  margin-bottom: 24px;
}

.view-header h1 {
  font-size: 22px;
  font-weight: 700;
  margin: 0;
}

.error-banner {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 10px 16px;
  background: #fef5f5;
  border: 1px solid #fecaca;
  border-radius: 8px;
  margin-bottom: 16px;
  font-size: 14px;
  color: #c62828;
}

.import-intro {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  margin-bottom: 20px;
  font-size: 14px;
  color: #6b7280;
}

.import-intro p {
  margin: 0;
}

.bank-label {
  font-size: 13px;
  color: #6b7280;
}

.review-info {
  margin-bottom: 16px;
}

.job-meta {
  display: flex;
  gap: 16px;
  font-size: 13px;
  color: #6b7280;
  flex-wrap: wrap;
}

.diagnostic-text {
  color: #c62828;
}

.pipeline-notice {
  text-align: center;
  padding: 40px 20px;
}

.pipeline-notice p {
  margin: 0 0 16px;
  color: #6b7280;
}

.commit-bar {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-top: 20px;
  padding-top: 16px;
  border-top: 1px solid var(--border-color, #e0e0e0);
}

.commit-right {
  display: flex;
  align-items: center;
  gap: 12px;
}

.bank-select select {
  padding: 8px 12px;
  border: 1px solid var(--border-color, #e0e0e0);
  border-radius: 6px;
  font-size: 14px;
  background: var(--bg-color, white);
  color: var(--text-color, #1f2937);
}

.primary-action {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 10px 20px;
  border: none;
  border-radius: 8px;
  background: var(--accent-color, #1976d2);
  color: white;
  font-size: 14px;
  font-weight: 600;
  cursor: pointer;
  transition: opacity 0.15s;
}

.primary-action:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.secondary-action {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 10px 20px;
  border: 1px solid var(--border-color, #e0e0e0);
  border-radius: 8px;
  background: transparent;
  font-size: 14px;
  cursor: pointer;
  color: var(--text-color, #1f2937);
}

.secondary-action:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.icon-button {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 36px;
  height: 36px;
  border: none;
  border-radius: 8px;
  background: transparent;
  cursor: pointer;
  color: var(--text-color, #1f2937);
}

.icon-button:hover {
  background: #f3f4f6;
}

.spin {
  animation: spin 1s linear infinite;
}

@keyframes spin {
  from { transform: rotate(0deg); }
  to { transform: rotate(360deg); }
}

.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  padding: 0;
  margin: -1px;
  overflow: hidden;
  clip: rect(0, 0, 0, 0);
  border: 0;
}
</style>