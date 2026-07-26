import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { appService } from '../services/appService'
import type { CreateImportJobInput, ImportJobDto, UpdateCandidateDecisionsInput } from '../types/app'
import { toErrorMessage } from '../utils/errors'
import { useWorkspaceStore } from './workspace'

export const useImportsStore = defineStore('imports', () => {
  const jobs = ref<ImportJobDto[]>([])
  const currentJob = ref<ImportJobDto | null>(null)
  const loading = ref(false)
  const error = ref('')

  const candidates = computed(() => currentJob.value?.candidates ?? [])
  // 单次遍历汇总：切换一个候选题的决定会同时失效所有计数，
  // 分开写四个 computed 就是四次全量扫描。
  const tally = computed(() => {
    let pending = 0
    let accepted = 0
    let rejected = 0
    let blocking = false
    for (const candidate of candidates.value) {
      if (candidate.decision === 'pending') pending += 1
      else if (candidate.decision === 'accepted') accepted += 1
      else if (candidate.decision === 'rejected') rejected += 1
      if (candidate.diagnostics.length > 0 && candidate.supported) blocking = true
    }
    return { pending, accepted, rejected, blocking }
  })
  const pendingCount = computed(() => tally.value.pending)
  const acceptedCount = computed(() => tally.value.accepted)
  const rejectedCount = computed(() => tally.value.rejected)
  const hasBlockingErrors = computed(() => tally.value.blocking)
  const canCommit = computed(() => acceptedCount.value > 0 && !hasBlockingErrors.value)

  /**
   * 统一的 action 外壳：loading + 错误捕获 + 成功与否的返回值。
   * 调用方必须根据返回值决定是否继续（比如失败时不要跳回列表页）。
   */
  async function run(action: () => Promise<void>): Promise<boolean> {
    loading.value = true
    error.value = ''
    try {
      await action()
      return true
    } catch (cause) {
      error.value = toErrorMessage(cause)
      return false
    } finally {
      loading.value = false
    }
  }

  async function loadJobs(profileId: string) {
    return run(async () => {
      jobs.value = await appService.listImportJobs(profileId)
    })
  }

  // 显式标注返回类型：闭包内赋值不参与 TS 的控制流收窄，
  // 不标注的话推断结果会退化成 null。
  async function createJob(input: CreateImportJobInput): Promise<ImportJobDto | null> {
    let job: ImportJobDto | null = null
    await run(async () => {
      job = await appService.createImportJob(input)
      jobs.value.unshift(job)
    })
    return job
  }

  async function loadJob(jobId: string) {
    return run(async () => {
      currentJob.value = await appService.getImportJob(jobId)
    })
  }

  async function runPipeline(jobId: string) {
    return run(async () => {
      currentJob.value = await appService.runImportPipeline(jobId)
    })
  }

  async function updateDecisions(input: UpdateCandidateDecisionsInput) {
    return run(async () => {
      currentJob.value = await appService.updateCandidateDecisions(input)
    })
  }

  async function commitJob(jobId: string) {
    return run(async () => {
      currentJob.value = await appService.commitImportJob(jobId)
      const workspace = useWorkspaceStore()
      await workspace.initialize()
    })
  }

  async function cancelJob(jobId: string) {
    return run(async () => {
      currentJob.value = await appService.cancelImportJob(jobId)
    })
  }

  function toggleCandidate(candidateId: string) {
    if (!currentJob.value) return
    const candidate = currentJob.value.candidates.find((c) => c.id === candidateId)
    if (!candidate) return
    const newDecision = candidate.decision === 'accepted' ? 'pending' : 'accepted'
    candidate.decision = newDecision
  }

  function acceptAll() {
    if (!currentJob.value) return
    for (const c of currentJob.value.candidates) {
      if (c.supported) c.decision = 'accepted'
    }
  }

  function rejectAll() {
    if (!currentJob.value) return
    for (const c of currentJob.value.candidates) {
      c.decision = 'rejected'
    }
  }

  return {
    jobs,
    currentJob,
    loading,
    error,
    candidates,
    pendingCount,
    acceptedCount,
    rejectedCount,
    hasBlockingErrors,
    canCommit,
    loadJobs,
    createJob,
    loadJob,
    runPipeline,
    updateDecisions,
    commitJob,
    cancelJob,
    toggleCandidate,
    acceptAll,
    rejectAll,
  }
})