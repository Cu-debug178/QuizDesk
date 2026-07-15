import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { appService } from '../services/appService'
import type {
  ActiveSession,
  Bootstrap,
  Question,
  Subject,
} from '../types/app'
import { usePreferencesStore } from './preferences'

export interface SubjectOverview extends Subject {
  typeBreakdown: { label: string; count: number }[]
}

export const useWorkspaceStore = defineStore('workspace', () => {
  const data = ref<Bootstrap | null>(null)
  const loading = ref(true)
  const error = ref('')
  const operationError = ref('')

  const profiles = computed(() => data.value?.profiles ?? [])
  const activeProfileId = computed(() => data.value?.activeProfileId ?? '')
  const activeProfile = computed(() => profiles.value.find(({ id }) => id === activeProfileId.value) ?? null)
  const subjects = computed(() => data.value?.subjects ?? [])
  const banks = computed(() => data.value?.banks ?? [])
  const sources = computed(() => data.value?.sources ?? [])
  const questions = computed(() => data.value?.questions ?? [])
  const stats = computed(() => data.value?.stats ?? null)
  const activeSession = computed(() => data.value?.activeSession ?? null)
  const subjectById = computed(() => new Map(subjects.value.map((subject) => [subject.id, subject])))
  const bankById = computed(() => new Map(banks.value.map((bank) => [bank.id, bank])))
  const sourceById = computed(() => new Map(sources.value.map((source) => [source.id, source])))
  const questionById = computed(() => new Map(questions.value.map((question) => [question.id, question])))

  const subjectOverviews = computed<SubjectOverview[]>(() => subjects.value.map((subject) => {
    const bankIds = new Set(banks.value.filter(({ subjectId }) => subjectId === subject.id).map(({ id }) => id))
    const subjectQuestions = questions.value.filter(({ bankId }) => bankIds.has(bankId))
    const counts = new Map<string, number>()
    for (const question of subjectQuestions) {
      counts.set(question.typeLabel, (counts.get(question.typeLabel) ?? 0) + 1)
    }
    const isOnlyLegacySubject = subjects.value.length === 1 && subject.id === 'subject-java'
    return {
      ...subject,
      sourceCount: isOnlyLegacySubject
        ? Math.max(subject.sourceCount, data.value?.sourceFileCount ?? 0)
        : subject.sourceCount,
      typeBreakdown: [...counts.entries()].map(([label, count]) => ({ label, count })),
    }
  }))

  function applyBootstrap(bootstrap: Bootstrap) {
    data.value = bootstrap
    usePreferencesStore().hydrate(bootstrap.activeProfileId, bootstrap.preferences)
  }

  async function initialize() {
    loading.value = true
    error.value = ''
    try {
      applyBootstrap(await appService.bootstrap())
    } catch (cause) {
      error.value = cause instanceof Error ? cause.message : String(cause)
    } finally {
      loading.value = false
    }
  }

  async function activateProfile(profileId: string) {
    if (!profileId || profileId === activeProfileId.value) return
    operationError.value = ''
    try {
      await usePreferencesStore().flush()
      applyBootstrap(await appService.activateProfile(profileId))
    } catch (cause) {
      operationError.value = cause instanceof Error ? cause.message : String(cause)
    }
  }

  async function createProfile(name: string) {
    const normalized = name.trim()
    if (!normalized) return
    operationError.value = ''
    try {
      await usePreferencesStore().flush()
      await appService.createProfile(normalized)
      applyBootstrap(await appService.bootstrap())
    } catch (cause) {
      operationError.value = cause instanceof Error ? cause.message : String(cause)
    }
  }

  function banksForSubject(subjectId: string) {
    return banks.value.filter((bank) => bank.subjectId === subjectId)
  }

  function questionsForBank(bankId: string): Question[] {
    return questions.value.filter((question) => question.bankId === bankId)
  }

  function setActiveSession(session: ActiveSession | null) {
    if (data.value) data.value = { ...data.value, activeSession: session }
  }

  return {
    data,
    loading,
    error,
    operationError,
    profiles,
    activeProfileId,
    activeProfile,
    subjects,
    subjectOverviews,
    banks,
    sources,
    questions,
    stats,
    activeSession,
    subjectById,
    bankById,
    sourceById,
    questionById,
    initialize,
    activateProfile,
    createProfile,
    banksForSubject,
    questionsForBank,
    setActiveSession,
  }
})
