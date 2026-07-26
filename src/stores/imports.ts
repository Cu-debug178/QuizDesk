import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { appService } from '../services/appService'
import type { CreateImportJobInput, ImportCandidateDto, ImportJobDto, UpdateCandidateDecisionsInput } from '../types/app'
import { useWorkspaceStore } from './workspace'

export const useImportsStore = defineStore('imports', () => {
  const jobs = ref<ImportJobDto[]>([])
  const currentJob = ref<ImportJobDto | null>(null)
  const loading = ref(false)
  const error = ref('')

  const candidates = computed(() => currentJob.value?.candidates ?? [])
  const pendingCount = computed(() => candidates.value.filter((c) => c.decision === 'pending').length)
  const acceptedCount = computed(() => candidates.value.filter((c) => c.decision === 'accepted').length)
  const rejectedCount = computed(() => candidates.value.filter((c) => c.decision === 'rejected').length)
  const unsupportedCandidates = computed(() => candidates.value.filter((c) => !c.supported))
  const duplicates = computed(() => candidates.value.filter((c) => c.duplicateOfQuestionId !== null))
  const hasBlockingErrors = computed(() => candidates.value.some((c) => c.diagnostics.length > 0 && c.supported))
  const canCommit = computed(() => acceptedCount.value > 0 && !hasBlockingErrors.value)

  async function loadJobs(profileId: string) {
    loading.value = true
    error.value = ''
    try {
      jobs.value = await appService.listImportJobs(profileId)
    } catch (cause) {
      error.value = cause instanceof Error ? cause.message : String(cause)
    } finally {
      loading.value = false
    }
  }

  async function createJob(input: CreateImportJobInput) {
    error.value = ''
    try {
      const job = await appService.createImportJob(input)
      jobs.value.unshift(job)
      return job
    } catch (cause) {
      error.value = cause instanceof Error ? cause.message : String(cause)
      return null
    }
  }

  async function loadJob(jobId: string) {
    loading.value = true
    error.value = ''
    try {
      currentJob.value = await appService.getImportJob(jobId)
    } catch (cause) {
      error.value = cause instanceof Error ? cause.message : String(cause)
    } finally {
      loading.value = false
    }
  }

  async function runPipeline(jobId: string) {
    error.value = ''
    try {
      currentJob.value = await appService.runImportPipeline(jobId)
    } catch (cause) {
      error.value = cause instanceof Error ? cause.message : String(cause)
    }
  }

  async function updateDecisions(input: UpdateCandidateDecisionsInput) {
    error.value = ''
    try {
      currentJob.value = await appService.updateCandidateDecisions(input)
    } catch (cause) {
      error.value = cause instanceof Error ? cause.message : String(cause)
    }
  }

  async function commitJob(jobId: string) {
    error.value = ''
    try {
      currentJob.value = await appService.commitImportJob(jobId)
      const workspace = useWorkspaceStore()
      await workspace.initialize()
    } catch (cause) {
      error.value = cause instanceof Error ? cause.message : String(cause)
    }
  }

  async function cancelJob(jobId: string) {
    error.value = ''
    try {
      currentJob.value = await appService.cancelImportJob(jobId)
    } catch (cause) {
      error.value = cause instanceof Error ? cause.message : String(cause)
    }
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
    unsupportedCandidates,
    duplicates,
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