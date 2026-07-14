import legacySeed from '../../src-tauri/resources/legacy-question-bank.json'
import type { AttemptResult, Bootstrap, OverrideAttemptInput, Profile, Progress, ProgressStatus, Question, SessionReport, StartSessionInput, SubmitAttemptInput } from '../types/app'
import { checkAnswer } from '../utils/grading'

interface BrowserState {
  profiles: Profile[]
  activeProfileId: string
  progress: Record<string, Progress>
}

const STORAGE_KEY = 'quizdesk-browser-preview-v1'
const emptyProgress = (): Progress => ({ attempts: 0, correct: 0, wrong: 0, consecutiveCorrect: 0, status: 'new' })

function loadState(): BrowserState {
  try {
    const stored = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? 'null') as BrowserState | null
    if (stored?.profiles?.length) return stored
  } catch {
    // A malformed preview cache should not prevent the desktop UI from loading.
  }
  return { profiles: [{ id: 'profile-default', name: '默认档案', isActive: true }], activeProfileId: 'profile-default', progress: {} }
}

let state = loadState()
const sessions = new Map<string, StartSessionInput>()
const attempts = new Map<string, { input: SubmitAttemptInput; result: AttemptResult }>()
const sourceById = new Map(legacySeed.sources.map((source) => [source.id, source]))

function saveState() {
  localStorage.setItem(STORAGE_KEY, JSON.stringify(state))
}

function progressKey(profileId: string, questionId: string) {
  return `${profileId}:${questionId}`
}

function toQuestion(raw: (typeof legacySeed.questions)[number], profileId: string): Question {
  const source = sourceById.get(raw.sourceFileId)
  return {
    id: raw.id,
    legacyId: raw.id,
    bankId: legacySeed.bank.id,
    source: raw.source,
    sourceType: source?.sourceType ?? raw.sourceType,
    originalNumber: raw.number,
    questionType: raw.questionType as Question['questionType'],
    typeLabel: raw.type,
    score: raw.score,
    stem: raw.stem,
    options: raw.options.map((content, index) => ({ key: content.match(/^\s*([A-Z])/i)?.[1]?.toUpperCase() ?? String.fromCharCode(65 + index), content })),
    answer: raw.answer,
    answerStatus: raw.answerStatus as Question['answerStatus'],
    studentAnswer: raw.studentAnswer,
    analysis: raw.analysis,
    progress: state.progress[progressKey(profileId, raw.id)] ?? emptyProgress(),
  }
}

export const browserService = {
  async bootstrap(): Promise<Bootstrap> {
    return {
      profiles: state.profiles,
      activeProfileId: state.activeProfileId,
      banks: [{ ...legacySeed.bank, questionCount: legacySeed.questions.length }],
      questions: legacySeed.questions.map((question) => toQuestion(question, state.activeProfileId)),
      sourceFileCount: legacySeed.audit.sourceFiles,
      duplicateGroupCount: legacySeed.audit.duplicateGroups,
    }
  },

  async createProfile(name: string): Promise<Profile> {
    const normalizedName = name.trim()
    if (!normalizedName || [...normalizedName].length > 40) throw new Error('档案名称需为 1-40 个字符')
    if (state.profiles.some((profile) => profile.name.toLowerCase() === normalizedName.toLowerCase())) {
      throw new Error('已存在同名学习档案')
    }
    const profile = { id: crypto.randomUUID(), name: normalizedName, isActive: true }
    state.profiles = state.profiles.map((item) => ({ ...item, isActive: false })).concat(profile)
    state.activeProfileId = profile.id
    saveState()
    return profile
  },

  async activateProfile(profileId: string): Promise<Bootstrap> {
    state.activeProfileId = profileId
    state.profiles = state.profiles.map((profile) => ({ ...profile, isActive: profile.id === profileId }))
    saveState()
    return this.bootstrap()
  },

  async startSession(input: StartSessionInput): Promise<{ id: string; questionCount: number }> {
    for (const [sessionId, session] of sessions) {
      if (session.profileId === input.profileId) sessions.delete(sessionId)
    }
    const id = crypto.randomUUID()
    sessions.set(id, input)
    return { id, questionCount: input.questionIds.length }
  },

  async finishSession(sessionId: string): Promise<SessionReport> {
    const session = sessions.get(sessionId)
    if (!session) throw new Error('刷题场次不存在或已结束')
    const sessionAttempts = [...attempts.values()].filter((attempt) => attempt.input.sessionId === sessionId)
    const correct = sessionAttempts.filter((attempt) => attempt.result.isCorrect === true).length
    const wrong = sessionAttempts.filter((attempt) => attempt.result.isCorrect === false).length
    const graded = correct + wrong
    const report = {
      sessionId,
      questionCount: session.questionIds.length,
      attempts: sessionAttempts.length,
      correct,
      wrong,
      accuracy: graded ? Math.round((correct / graded) * 100) : 0,
      elapsedMs: sessionAttempts.reduce((sum, attempt) => sum + Math.max(0, attempt.input.elapsedMs), 0),
    }
    sessions.delete(sessionId)
    return report
  },

  async submitAttempt(input: SubmitAttemptInput): Promise<AttemptResult> {
    if (!sessions.has(input.sessionId)) throw new Error('刷题场次不存在，请重新开始')
    const raw = legacySeed.questions.find((question) => question.id === input.questionId)
    if (!raw) throw new Error('题目不存在')
    const automatic = checkAnswer({ questionType: raw.questionType as Question['questionType'], answer: raw.answer }, input.userAnswer)
    const isCorrect = input.manualCorrect ?? automatic
    const key = progressKey(input.profileId, input.questionId)
    const progress = { ...(state.progress[key] ?? emptyProgress()) }
    progress.attempts += 1
    if (isCorrect === true) {
      progress.correct += 1
      progress.consecutiveCorrect += 1
      if (progress.status === 'mistake') progress.status = 'weak'
    } else if (isCorrect === false) {
      progress.wrong += 1
      progress.consecutiveCorrect = 0
      progress.status = 'mistake'
    }
    state.progress[key] = progress
    saveState()
    const result: AttemptResult = {
      attemptId: crypto.randomUUID(),
      isCorrect,
      gradingMethod: input.manualCorrect !== undefined ? 'manual' : automatic === null ? 'pending' : 'automatic',
      answer: raw.answer,
      answerStatus: raw.answerStatus,
      explanation: raw.analysis,
      progress,
    }
    attempts.set(result.attemptId, { input, result })
    return result
  },

  async overrideAttempt(input: OverrideAttemptInput): Promise<AttemptResult> {
    const attempt = attempts.get(input.attemptId)
    if (!attempt) throw new Error('找不到需要改判的作答记录')
    const key = progressKey(attempt.input.profileId, attempt.input.questionId)
    const progress = { ...(state.progress[key] ?? emptyProgress()) }
    if (attempt.result.isCorrect === true) progress.correct = Math.max(0, progress.correct - 1)
    if (attempt.result.isCorrect === false) progress.wrong = Math.max(0, progress.wrong - 1)
    if (input.isCorrect) {
      progress.correct += 1
      progress.consecutiveCorrect = Math.max(1, progress.consecutiveCorrect)
      if (progress.status === 'mistake') progress.status = 'weak'
    } else {
      progress.wrong += 1
      progress.consecutiveCorrect = 0
      progress.status = 'mistake'
    }
    state.progress[key] = progress
    saveState()
    attempt.result = { ...attempt.result, isCorrect: input.isCorrect, gradingMethod: 'manual', progress }
    return attempt.result
  },

  async setProgressStatus(profileId: string, questionId: string, status: ProgressStatus): Promise<Progress> {
    const key = progressKey(profileId, questionId)
    state.progress[key] = { ...(state.progress[key] ?? emptyProgress()), status }
    saveState()
    return state.progress[key]
  },
}
