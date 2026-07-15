import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import type { AttemptResult, Bootstrap, ProgressStatus, Question, QuizMode, SessionReport } from '../types/app'
import { appService } from '../services/appService'

export const useQuizStore = defineStore('quiz', () => {
  const data = ref<Bootstrap | null>(null)
  const loading = ref(true)
  const error = ref('')
  const mode = ref<QuizMode>('quiz')
  const sourceFilter = ref('all')
  const typeFilter = ref('all')
  const keyword = ref('')
  const random = ref(false)
  const drawCount = ref(20)
  const quizIds = ref<string[]>([])
  const currentIndex = ref(0)
  const sessionId = ref('')
  const sessionReport = ref<SessionReport | null>(null)
  const selected = ref<string[]>([])
  const textAnswer = ref('')
  const revealed = ref(false)
  const result = ref<boolean | null>(null)
  const attemptResult = ref<AttemptResult | null>(null)
  const submitting = ref(false)
  const questionStartedAt = ref(Date.now())
  const helpOpen = ref(false)
  const commandPaletteOpen = ref(false)
  let startGeneration = 0
  let questionVersion = 0
  let sessionChain: Promise<unknown> = Promise.resolve()

  const activeProfile = computed(() => data.value?.profiles.find((profile) => profile.id === data.value?.activeProfileId))
  const bank = computed(() => data.value?.banks[0])
  const questionMap = computed(() => new Map(data.value?.questions.map((question) => [question.id, question]) ?? []))
  const quizQuestions = computed(() => quizIds.value.map((id) => questionMap.value.get(id)).filter((question): question is Question => Boolean(question)))
  const currentQuestion = computed(() => quizQuestions.value[currentIndex.value] ?? null)
  const sources = computed(() => [...new Set(data.value?.questions.map((question) => question.source) ?? [])])
  const types = computed(() => [...new Set(data.value?.questions.map((question) => question.typeLabel) ?? [])])
  const stats = computed(() => {
    const questions = data.value?.questions ?? []
    const attempts = questions.reduce((sum, question) => sum + question.progress.attempts, 0)
    const correct = questions.reduce((sum, question) => sum + question.progress.correct, 0)
    const wrong = questions.reduce((sum, question) => sum + question.progress.wrong, 0)
    return {
      attempts,
      accuracy: correct + wrong > 0 ? Math.round((correct / (correct + wrong)) * 100) : 0,
      mistakes: questions.filter((question) => question.progress.status === 'mistake' || question.progress.wrong > 0).length,
      mastered: questions.filter((question) => question.progress.status === 'mastered').length,
    }
  })

  async function initialize() {
    loading.value = true
    error.value = ''
    try {
      data.value = await appService.bootstrap()
      await startQuiz()
    } catch (cause) {
      error.value = cause instanceof Error ? cause.message : String(cause)
    } finally {
      loading.value = false
    }
  }

  function matchingQuestions() {
    const needle = keyword.value.trim().toLowerCase()
    return (data.value?.questions ?? []).filter((question) => {
      if (sourceFilter.value !== 'all' && question.source !== sourceFilter.value) return false
      if (typeFilter.value !== 'all' && question.typeLabel !== typeFilter.value) return false
      if (mode.value === 'mistakes' && question.progress.wrong === 0 && !['mistake', 'weak'].includes(question.progress.status)) return false
      if (needle && !`${question.stem} ${question.options.map((option) => option.content).join(' ')} ${question.source}`.toLowerCase().includes(needle)) return false
      return true
    })
  }

  async function startQuiz() {
    if (!data.value || !bank.value) return
    error.value = ''
    const generation = ++startGeneration
    let questions = matchingQuestions()
    if (random.value) questions = shuffle(questions)
    questions = questions.slice(0, Math.max(1, Math.min(drawCount.value, questions.length)))
    const questionIds = questions.map((question) => question.id)
    if (questions.length) {
      const request = {
        profileId: data.value.activeProfileId,
        bankId: bank.value.id,
        mode: mode.value,
        replaceActive: true,
        questions: questions.map((question) => ({
          questionId: question.id,
          optionOrder: question.options.map((option) => option.key),
        })),
      }
      const sessionPromise = sessionChain.then(() => appService.startSession(request))
      sessionChain = sessionPromise.catch(() => undefined)
      let session
      try {
        session = await sessionPromise
      } catch (cause) {
        if (generation === startGeneration) error.value = cause instanceof Error ? cause.message : String(cause)
        return
      }
      if (generation !== startGeneration) return
      quizIds.value = questionIds
      currentIndex.value = 0
      sessionReport.value = null
      sessionId.value = session.id
      resetQuestion()
    } else {
      if (generation !== startGeneration) return
      quizIds.value = []
      currentIndex.value = 0
      sessionReport.value = null
      sessionId.value = ''
      resetQuestion()
    }
  }

  function resetQuestion() {
    questionVersion += 1
    selected.value = []
    textAnswer.value = ''
    result.value = null
    attemptResult.value = null
    revealed.value = mode.value === 'study'
    questionStartedAt.value = Date.now()
  }

  function currentAnswer() {
    if (currentQuestion.value?.questionType === 'fill_blank') return textAnswer.value.trim()
    return [...selected.value].sort().join('')
  }

  async function selectOption(key: string) {
    const question = currentQuestion.value
    if (!question || revealed.value || submitting.value) return
    if (question.questionType === 'multiple_choice') {
      selected.value = selected.value.includes(key) ? selected.value.filter((item) => item !== key) : [...selected.value, key]
      return
    }
    selected.value = [key]
    await submit()
  }

  async function submit(manualCorrect?: boolean) {
    const question = currentQuestion.value
    const profileId = data.value?.activeProfileId
    const answer = currentAnswer()
    if (!question || !profileId || !sessionId.value || !answer || submitting.value) return
    submitting.value = true
    try {
      const response = manualCorrect !== undefined && attemptResult.value
        ? await appService.overrideAttempt(attemptResult.value.attemptId, manualCorrect)
        : await appService.submitAttempt({
            sessionId: sessionId.value,
            profileId,
            questionId: question.id,
            userAnswer: answer,
            elapsedMs: Date.now() - questionStartedAt.value,
            manualCorrect,
          })
      question.progress = response.progress
      attemptResult.value = response
      result.value = response.isCorrect
      revealed.value = true
      if (response.isCorrect === true && manualCorrect === undefined) {
        const scheduledVersion = questionVersion
        window.setTimeout(() => {
          if (questionVersion === scheduledVersion && currentQuestion.value?.id === question.id) void next()
        }, 420)
      }
    } catch (cause) {
      error.value = cause instanceof Error ? cause.message : String(cause)
    } finally {
      submitting.value = false
    }
  }

  async function next() {
    if (currentIndex.value >= quizQuestions.value.length - 1) {
      if (revealed.value) await finishSession()
      return
    }
    currentIndex.value += 1
    resetQuestion()
  }

  async function finishSession() {
    if (!sessionId.value || sessionReport.value || submitting.value) return
    submitting.value = true
    try {
      sessionReport.value = await appService.finishSession(sessionId.value)
    } catch (cause) {
      error.value = cause instanceof Error ? cause.message : String(cause)
    } finally {
      submitting.value = false
    }
  }

  function previous() {
    if (currentIndex.value <= 0) return
    currentIndex.value -= 1
    resetQuestion()
  }

  function reveal() {
    revealed.value = true
  }

  async function setStatus(status: ProgressStatus) {
    const question = currentQuestion.value
    const profileId = data.value?.activeProfileId
    if (!question || !profileId) return
    try {
      question.progress = await appService.setProgressStatus(profileId, question.id, status)
    } catch (cause) {
      error.value = cause instanceof Error ? cause.message : String(cause)
    }
  }

  async function changeMode(nextMode: QuizMode) {
    mode.value = nextMode
    await startQuiz()
  }

  async function activateProfile(profileId: string) {
    try {
      data.value = await appService.activateProfile(profileId)
      await startQuiz()
    } catch (cause) {
      error.value = cause instanceof Error ? cause.message : String(cause)
    }
  }

  async function createProfile(name: string) {
    if (!name.trim()) return
    try {
      await appService.createProfile(name)
      data.value = await appService.bootstrap()
      await startQuiz()
    } catch (cause) {
      error.value = cause instanceof Error ? cause.message : String(cause)
    }
  }

  function shuffle<T>(values: T[]) {
    const output = [...values]
    for (let index = output.length - 1; index > 0; index -= 1) {
      const swapIndex = Math.floor(Math.random() * (index + 1))
      ;[output[index], output[swapIndex]] = [output[swapIndex]!, output[index]!]
    }
    return output
  }

  return {
    data, loading, error, mode, sourceFilter, typeFilter, keyword, random, drawCount,
    quizIds, currentIndex, sessionId, sessionReport, selected, textAnswer, revealed, result,
    attemptResult, submitting, helpOpen, commandPaletteOpen, activeProfile, bank,
    quizQuestions, currentQuestion, sources, types, stats, initialize, startQuiz,
    selectOption, submit, next, previous, reveal, setStatus, changeMode, finishSession,
    activateProfile, createProfile,
  }
})
