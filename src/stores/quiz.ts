import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { appService } from '../services/appService'
import { toErrorMessage } from '../utils/errors'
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

export interface SessionAttemptSummary {
  attemptId: string
  questionId: string
  isCorrect: boolean | null
  elapsedMs: number
}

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
  const sessionAttempts = ref<SessionAttemptSummary[]>([])
  const submitting = ref(false)
  const error = ref('')
  const questionStartedAt = ref(Date.now())
  let questionVersion = 0
  let advanceTimer: number | undefined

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
  const sessionAccuracy = computed(() => {
    const graded = sessionAttempts.value.filter(({ isCorrect }) => isCorrect !== null)
    if (!graded.length) return null
    const correct = graded.filter(({ isCorrect }) => isCorrect).length
    return Math.round((correct / graded.length) * 100)
  })
  const sessionStreak = computed(() => sessionAttempts.value
    .slice()
    .reverse()
    .findIndex(({ isCorrect }) => isCorrect !== true))
  const consecutiveCorrect = computed(() => {
    const firstNonCorrect = sessionStreak.value
    return firstNonCorrect === -1 ? sessionAttempts.value.length : firstNonCorrect
  })
  const recentAttempts = computed(() => sessionAttempts.value.slice(-10))

  /**
   * 取消排队中的自动跳题。离开答题页时必须调用：
   * 否则答对后 420ms 的定时器会在页面已经卸载后继续推进 currentIndex、
   * 向后端写入位置——用户看不到的状态变更。
   */
  function cancelPendingAdvance() {
    if (advanceTimer !== undefined) {
      window.clearTimeout(advanceTimer)
      advanceTimer = undefined
    }
  }

  function resetQuestion() {
    questionVersion += 1
    cancelPendingAdvance()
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
    sessionAttempts.value = []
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
      error.value = toErrorMessage(cause)
      throw cause
    }
  }

  function currentAnswer() {
    const question = currentQuestion.value
    if (question?.questionType === 'fill_blank') return textAnswer.value.trim()
    if (question?.questionType === 'true_false') {
      const option = question.options.find(({ key }) => key === selected.value[0])
      const content = option?.content.replace(/^\s*[A-Z]\s*[.．、]\s*/i, '').trim() ?? ''
      if (/^(对|正确|true)$/i.test(content)) return '对'
      if (/^(错|错误|false)$/i.test(content)) return '错'
      return content
    }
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
    if (!question || !workspace.activeProfileId || !sessionId.value || submitting.value) return
    if (!answer && manualCorrect === undefined) return
    submitting.value = true
    error.value = ''
    try {
      let response: AttemptResult
      if (manualCorrect !== undefined && attemptResult.value) {
        response = await appService.overrideAttempt(attemptResult.value.attemptId, manualCorrect)
        const summary = sessionAttempts.value.find(({ attemptId }) => attemptId === response.attemptId)
        if (summary) summary.isCorrect = manualCorrect
      } else {
        const elapsedMs = Date.now() - questionStartedAt.value
        response = await appService.submitAttempt({
            sessionId: sessionId.value,
            profileId: workspace.activeProfileId,
            questionId: question.id,
            userAnswer: answer,
            elapsedMs,
            manualCorrect,
          })
        sessionAttempts.value.push({
          attemptId: response.attemptId,
          questionId: question.id,
          isCorrect: response.isCorrect,
          elapsedMs,
        })
      }
      question.progress = response.progress
      attemptResult.value = response
      result.value = response.isCorrect
      revealed.value = true
      if (response.isCorrect === true && manualCorrect === undefined) {
        const scheduledVersion = questionVersion
        cancelPendingAdvance()
        advanceTimer = window.setTimeout(() => {
          advanceTimer = undefined
          if (questionVersion === scheduledVersion && currentQuestion.value?.id === question.id) void next()
        }, 420)
      }
    } catch (cause) {
      error.value = toErrorMessage(cause)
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
      error.value = toErrorMessage(cause)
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
      sessionReport.value = await appService.finishSession(sessionId.value, workspace.activeProfileId)
      workspace.setActiveSession(null)
    } catch (cause) {
      error.value = toErrorMessage(cause)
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
      error.value = toErrorMessage(cause)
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
    sessionAttempts.value = []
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
    sessionAttempts,
    submitting,
    error,
    quizQuestions,
    currentQuestion,
    currentOptionOrder,
    sessionSourceNames,
    sessionAccuracy,
    consecutiveCorrect,
    recentAttempts,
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
    cancelPendingAdvance,
  }
})
