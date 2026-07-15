import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { appService } from '../services/appService'
import type {
  AttemptResult,
  ProgressStatus,
  Question,
  QuizMode,
  Session,
  SessionQuestion,
  SessionReport,
} from '../types/app'
import { createOptionPresentation } from '../features/quiz/optionPresentation'
import { filterQuestions } from '../features/quiz/questionFilter'
import type { QuizComposerCriteria } from '../features/quiz/questionFilter'
import { useWorkspaceStore } from './workspace'

export const useQuizStore = defineStore('quiz', () => {
  const workspace = useWorkspaceStore()
  const mode = ref<QuizMode>('quiz')
  const sessionId = ref('')
  const sessionBankId = ref('')
  const sessionSourceFileIds = ref<string[]>([])
  const questionIds = ref<string[]>([])
  const optionOrders = ref<Record<string, string[]>>({})
  const currentIndex = ref(0)
  const sessionReport = ref<SessionReport | null>(null)
  const selected = ref<string[]>([])
  const textAnswer = ref('')
  const revealed = ref(false)
  const result = ref<boolean | null>(null)
  const attemptResult = ref<AttemptResult | null>(null)
  const submitting = ref(false)
  const error = ref('')
  const questionStartedAt = ref(Date.now())
  let questionVersion = 0

  const quizQuestions = computed(() => questionIds.value
    .map((id) => workspace.questionById.get(id))
    .filter((question): question is Question => Boolean(question)))
  const currentQuestion = computed(() => quizQuestions.value[currentIndex.value] ?? null)
  const currentOptionOrder = computed(() => {
    const question = currentQuestion.value
    if (!question) return []
    return optionOrders.value[question.id] ?? question.options.map(({ key }) => key)
  })
  const sessionSourceNames = computed(() => {
    return sessionSourceFileIds.value
      .map((sourceId) => workspace.sourceById.get(sourceId)?.originalName)
      .filter((name): name is string => Boolean(name))
  })

  function resetQuestion() {
    questionVersion += 1
    selected.value = []
    textAnswer.value = ''
    result.value = null
    attemptResult.value = null
    revealed.value = mode.value === 'study'
    questionStartedAt.value = Date.now()
  }

  function beginSession(
    nextSessionId: string,
    bankId: string,
    nextMode: QuizMode,
    questions: SessionQuestion[],
    position = 0,
    sourceFileIds?: string[],
  ) {
    sessionId.value = nextSessionId
    sessionBankId.value = bankId
    mode.value = nextMode
    questionIds.value = questions.map(({ questionId }) => questionId)
    sessionSourceFileIds.value = sourceFileIds?.length
      ? [...sourceFileIds]
      : [...new Set(questions.flatMap(({ questionId }) => (
          workspace.questionById.get(questionId)?.sourceFileIds ?? []
        )))]
    optionOrders.value = Object.fromEntries(
      questions.map(({ questionId, optionOrder }) => [questionId, [...optionOrder]]),
    )
    currentIndex.value = Math.min(Math.max(0, position), Math.max(0, questions.length - 1))
    sessionReport.value = null
    error.value = ''
    workspace.setActiveSession({
      id: nextSessionId,
      bankId,
      mode: nextMode,
      currentPosition: currentIndex.value,
      questions: questions.map((question) => ({
        questionId: question.questionId,
        optionOrder: [...question.optionOrder],
      })),
    })
    resetQuestion()
  }

  function restoreActiveSession() {
    const session = workspace.activeSession
    if (!session) return false
    beginSession(
      session.id,
      session.bankId,
      session.mode,
      session.questions,
      session.currentPosition,
    )
    return true
  }

  function shuffle<T>(values: T[]) {
    const output = [...values]
    for (let index = output.length - 1; index > 0; index -= 1) {
      const target = Math.floor(Math.random() * (index + 1))
      ;[output[index], output[target]] = [output[target]!, output[index]!]
    }
    return output
  }

  async function startQuiz(criteria: QuizComposerCriteria, replaceActive = false): Promise<Session> {
    const matches = filterQuestions(workspace.questions, criteria)
    if (!matches.length) {
      error.value = '当前条件没有匹配题目'
      throw new Error(error.value)
    }
    const ordered = criteria.randomQuestions ? shuffle(matches) : matches
    const selectedQuestions = ordered.slice(0, Math.min(
      Math.max(1, Number(criteria.drawCount) || 1),
      ordered.length,
    ))
    const questions: SessionQuestion[] = selectedQuestions.map((question) => ({
      questionId: question.id,
      optionOrder: createOptionPresentation(
        question.options.map(({ key }) => key),
        criteria.shuffleOptions && ['single_choice', 'multiple_choice'].includes(question.questionType),
      ),
    }))
    try {
      const session = await appService.startSession({
        profileId: workspace.activeProfileId,
        bankId: criteria.bankId,
        mode: criteria.mode,
        replaceActive,
        questions,
      })
      beginSession(session.id, criteria.bankId, criteria.mode, questions, 0, criteria.sourceFileIds)
      return session
    } catch (cause) {
      if (!replaceActive && cause instanceof Error && cause.message.includes('未完成场次')) {
        const confirmed = window.confirm('当前档案有未完成场次，放弃它并开始新的一组吗？')
        if (confirmed) return startQuiz(criteria, true)
      }
      error.value = cause instanceof Error ? cause.message : String(cause)
      throw cause
    }
  }

  function currentAnswer() {
    if (currentQuestion.value?.questionType === 'fill_blank') return textAnswer.value.trim()
    return [...selected.value].sort().join('')
  }

  async function selectOption(key: string) {
    const question = currentQuestion.value
    if (!question || revealed.value || submitting.value) return
    if (question.questionType === 'multiple_choice') {
      selected.value = selected.value.includes(key)
        ? selected.value.filter((item) => item !== key)
        : [...selected.value, key]
      return
    }
    selected.value = [key]
    await submit()
  }

  async function submit(manualCorrect?: boolean) {
    const question = currentQuestion.value
    const answer = currentAnswer()
    if (!question || !workspace.activeProfileId || !sessionId.value || !answer || submitting.value) return
    submitting.value = true
    error.value = ''
    try {
      const response = manualCorrect !== undefined && attemptResult.value
        ? await appService.overrideAttempt(attemptResult.value.attemptId, manualCorrect)
        : await appService.submitAttempt({
            sessionId: sessionId.value,
            profileId: workspace.activeProfileId,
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

  async function navigate(position: number) {
    if (!sessionId.value || !workspace.activeProfileId) return
    currentIndex.value = position
    resetQuestion()
    try {
      await appService.setSessionPosition(sessionId.value, workspace.activeProfileId, position)
      const session = workspace.activeSession
      if (session?.id === sessionId.value) session.currentPosition = position
    } catch (cause) {
      error.value = cause instanceof Error ? cause.message : String(cause)
    }
  }

  async function next() {
    if (currentIndex.value >= quizQuestions.value.length - 1) {
      if (revealed.value) await finishSession()
      return
    }
    await navigate(currentIndex.value + 1)
  }

  async function previous() {
    if (currentIndex.value <= 0) return
    await navigate(currentIndex.value - 1)
  }

  async function finishSession() {
    if (!sessionId.value || sessionReport.value || submitting.value) return
    submitting.value = true
    error.value = ''
    try {
      sessionReport.value = await appService.finishSession(sessionId.value)
      workspace.setActiveSession(null)
    } catch (cause) {
      error.value = cause instanceof Error ? cause.message : String(cause)
    } finally {
      submitting.value = false
    }
  }

  function reveal() {
    revealed.value = true
  }

  async function setStatus(status: ProgressStatus) {
    const question = currentQuestion.value
    if (!question || !workspace.activeProfileId) return
    try {
      question.progress = await appService.setProgressStatus(workspace.activeProfileId, question.id, status)
    } catch (cause) {
      error.value = cause instanceof Error ? cause.message : String(cause)
    }
  }

  function clearSession() {
    sessionId.value = ''
    sessionBankId.value = ''
    sessionSourceFileIds.value = []
    questionIds.value = []
    optionOrders.value = {}
    currentIndex.value = 0
    sessionReport.value = null
    workspace.setActiveSession(null)
    resetQuestion()
  }

  return {
    mode,
    sessionId,
    sessionBankId,
    sessionSourceFileIds,
    questionIds,
    optionOrders,
    currentIndex,
    sessionReport,
    selected,
    textAnswer,
    revealed,
    result,
    attemptResult,
    submitting,
    error,
    quizQuestions,
    currentQuestion,
    currentOptionOrder,
    sessionSourceNames,
    beginSession,
    restoreActiveSession,
    startQuiz,
    selectOption,
    submit,
    next,
    previous,
    finishSession,
    reveal,
    setStatus,
    clearSession,
  }
})
