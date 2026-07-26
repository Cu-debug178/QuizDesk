import legacySeed from '../../src-tauri/resources/legacy-question-bank.json'
import { activeSessionSchema, profilePreferencesSchema } from '../types/app'
import type {
  ActiveSession, AttemptResult, Bootstrap, CreateImportJobInput, ImportCandidateDto, ImportJobDto,
  OverrideAttemptInput, PlatformAccountStatus, Profile, ProfilePreferences,
  Progress, ProgressStatus, Question, RemoteCourse, RemoteSource, SavePreferencesInput, Session, SessionReport,
  SetSessionPositionInput, StartSessionInput, SubmitAttemptInput, UpdateCandidateDecisionsInput,
} from '../types/app'
import type { DiscoverSourcesInput } from './appService'
import { validateOptionOrder } from '../features/quiz/optionPresentation'
import { checkAnswer } from '../utils/grading'

interface BrowserAttempt {
  input: SubmitAttemptInput
  result: AttemptResult
}

interface BrowserState {
  profiles: Profile[]
  activeProfileId: string
  progress: Record<string, Progress>
  preferences: Record<string, ProfilePreferences>
  activeSessions: Record<string, ActiveSession>
  attempts: Record<string, BrowserAttempt>
}

const STORAGE_KEY = 'quizdesk-browser-preview-v2'
const DEFAULT_PROFILE_ID = 'profile-default'
const SUBJECT_ID = 'subject-java'
const emptyProgress = (): Progress => ({
  attempts: 0,
  correct: 0,
  wrong: 0,
  consecutiveCorrect: 0,
  status: 'new',
  lastReviewedAt: null,
})
const defaultPreferences = (): ProfilePreferences => ({
  statsVisible: true,
  statsRatio: 0.22,
  shuffleOptions: false,
  optionLabels: ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I'],
  keyBindings: {},
})

function defaultState(): BrowserState {
  return {
    profiles: [{ id: DEFAULT_PROFILE_ID, name: '默认档案', isActive: true }],
    activeProfileId: DEFAULT_PROFILE_ID,
    progress: {},
    preferences: { [DEFAULT_PROFILE_ID]: defaultPreferences() },
    activeSessions: {},
    attempts: {},
  }
}

function loadState(): BrowserState {
  try {
    const stored = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? 'null') as Partial<BrowserState> | null
    if (stored?.profiles?.length && stored.activeProfileId) {
      const profileIds = new Set(stored.profiles.map(({ id }) => id))
      const preferences: Record<string, ProfilePreferences> = {}
      for (const profile of stored.profiles) {
        const candidate = stored.preferences?.[profile.id]
        preferences[profile.id] = candidate
          ? profilePreferencesSchema.catch(defaultPreferences()).parse(candidate)
          : defaultPreferences()
      }
      const activeSessions: Record<string, ActiveSession> = {}
      for (const [profileId, candidate] of Object.entries(stored.activeSessions ?? {})) {
        if (!profileIds.has(profileId)) continue
        const parsed = activeSessionSchema.safeParse(candidate)
        if (parsed.success) activeSessions[profileId] = parsed.data
      }
      return {
        profiles: stored.profiles,
        activeProfileId: stored.activeProfileId,
        progress: stored.progress ?? {},
        preferences,
        activeSessions,
        attempts: stored.attempts ?? {},
      }
    }
  } catch {
    // A malformed preview cache should not prevent the desktop UI from loading.
  }
  return defaultState()
}

let state = loadState()
const sourceById = new Map(legacySeed.sources.map((source) => [source.id, source]))

const connectedStatus = (displayName: string, hint: string | null = null): PlatformAccountStatus => ({
  id: 'chaoxing-account', provider: 'chaoxing', displayName, usernameHint: hint,
  status: 'connected', lastAuthenticatedAt: new Date().toISOString(),
})
const disconnectedStatus = (): PlatformAccountStatus => ({
  id: 'chaoxing-account', provider: 'chaoxing', displayName: '', usernameHint: null,
  status: 'disconnected', lastAuthenticatedAt: null,
})
const browserPlatform: { status: PlatformAccountStatus } = { status: disconnectedStatus() }

function saveState() {
  localStorage.setItem(STORAGE_KEY, JSON.stringify(state))
}

function progressKey(profileId: string, questionId: string) {
  return `${profileId}:${questionId}`
}

function toQuestion(raw: (typeof legacySeed.questions)[number], profileId: string): Question {
  const source = sourceById.get(raw.sourceFileId)
  const savedProgress = state.progress[progressKey(profileId, raw.id)]
  return {
    id: raw.id,
    legacyId: raw.id,
    bankId: legacySeed.bank.id,
    source: raw.source,
    sourceType: source?.sourceType ?? raw.sourceType,
    sourceFileIds: [raw.sourceFileId],
    originalNumber: raw.number,
    questionType: raw.questionType as Question['questionType'],
    typeLabel: raw.type,
    score: raw.score,
    stem: raw.stem,
    options: raw.options.map((content, index) => ({
      key: content.match(/^\s*([A-Z])/i)?.[1]?.toUpperCase() ?? String.fromCharCode(65 + index),
      content,
    })),
    answer: raw.answer,
    answerStatus: raw.answerStatus as Question['answerStatus'],
    studentAnswer: raw.studentAnswer,
    analysis: raw.analysis,
    progress: savedProgress ? { ...emptyProgress(), ...savedProgress } : emptyProgress(),
  }
}

function currentQuestions() {
  return legacySeed.questions.map((question) => toQuestion(question, state.activeProfileId))
}

function profileStats(questions: Question[]) {
  const attempts = questions.reduce((sum, question) => sum + question.progress.attempts, 0)
  const correct = questions.reduce((sum, question) => sum + question.progress.correct, 0)
  const wrong = questions.reduce((sum, question) => sum + question.progress.wrong, 0)
  const graded = correct + wrong
  return {
    attempts,
    correct,
    wrong,
    accuracy: graded ? Math.round((correct / graded) * 100) : null,
    mastered: questions.filter((question) => question.progress.status === 'mastered').length,
    weak: questions.filter((question) => question.progress.status === 'weak').length,
    mistakes: questions.filter((question) => question.progress.status === 'mistake').length,
    dueReviews: 0,
  }
}

function findActiveSession(sessionId: string) {
  const entry = Object.entries(state.activeSessions).find(([, session]) => session.id === sessionId)
  if (!entry) throw new Error('刷题场次不存在或已结束')
  return entry
}

export const browserService = {
  async bootstrap(): Promise<Bootstrap> {
    const questions = currentQuestions()
    const linkedSources = new Set(legacySeed.questions.map((question) => question.sourceFileId))
    return {
      profiles: state.profiles,
      activeProfileId: state.activeProfileId,
      subjects: [{
        id: SUBJECT_ID,
        name: 'Java',
        description: 'Java 相关题库',
        accent: '#19764d',
        sortOrder: 0,
        questionCount: questions.length,
        sourceCount: linkedSources.size,
        bankCount: 1,
      }],
      banks: [{ ...legacySeed.bank, subjectId: SUBJECT_ID, questionCount: questions.length }],
      sources: legacySeed.sources.map((source) => ({
        id: source.id,
        originalName: source.originalName,
        sourceType: source.sourceType,
        questionCount: legacySeed.questions.filter((question) => question.sourceFileId === source.id).length,
      })),
      questions,
      preferences: state.preferences[state.activeProfileId] ?? defaultPreferences(),
      activeSession: state.activeSessions[state.activeProfileId] ?? null,
      stats: profileStats(questions),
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
    state.preferences[profile.id] = defaultPreferences()
    saveState()
    return profile
  },

  async activateProfile(profileId: string): Promise<Bootstrap> {
    if (!state.profiles.some((profile) => profile.id === profileId)) throw new Error('档案不存在')
    state.activeProfileId = profileId
    state.profiles = state.profiles.map((profile) => ({ ...profile, isActive: profile.id === profileId }))
    saveState()
    return this.bootstrap()
  },

  async savePreferences(input: SavePreferencesInput): Promise<ProfilePreferences> {
    if (!state.profiles.some((profile) => profile.id === input.profileId)) throw new Error('档案不存在')
    const preferences = profilePreferencesSchema.parse(input.preferences)
    state.preferences[input.profileId] = preferences
    saveState()
    return preferences
  },

  async startSession(input: StartSessionInput): Promise<Session> {
    if (!input.questions.length) throw new Error('场次至少需要一道题')
    if (!state.profiles.some((profile) => profile.id === input.profileId)) throw new Error('档案不存在')
    if (state.activeSessions[input.profileId] && !input.replaceActive) throw new Error('当前档案存在未完成场次')
    const questions = currentQuestions()
    const seen = new Set<string>()
    for (const item of input.questions) {
      if (seen.has(item.questionId)) throw new Error('同一场次不能重复包含题目')
      seen.add(item.questionId)
      const question = questions.find(({ id }) => id === item.questionId)
      if (!question || question.bankId !== input.bankId) throw new Error(`题目 ${item.questionId} 不属于当前题库`)
      const canonicalKeys = question.options.map(({ key }) => key)
      if (!validateOptionOrder(canonicalKeys, item.optionOrder)) {
        throw new Error(`题目 ${question.id} 的选项显示顺序无效`)
      }
    }
    const session: ActiveSession = {
      id: crypto.randomUUID(),
      bankId: input.bankId,
      mode: input.mode,
      currentPosition: 0,
      questions: input.questions.map((question) => ({
        questionId: question.questionId,
        optionOrder: [...question.optionOrder],
      })),
    }
    state.activeSessions[input.profileId] = session
    saveState()
    return { id: session.id, questionCount: session.questions.length }
  },

  async setSessionPosition(input: SetSessionPositionInput): Promise<void> {
    const session = state.activeSessions[input.profileId]
    if (!session || session.id !== input.sessionId || input.position < 0 || input.position >= session.questions.length) {
      throw new Error('场次位置无效')
    }
    session.currentPosition = input.position
    saveState()
  },

  async finishSession(sessionId: string, profileId: string): Promise<SessionReport> {
    const [ownerProfileId, session] = findActiveSession(sessionId)
    if (profileId !== ownerProfileId) throw new Error('场次不属于当前学习档案')
    const sessionAttempts = Object.values(state.attempts).filter((attempt) => attempt.input.sessionId === sessionId)
    const correct = sessionAttempts.filter((attempt) => attempt.result.isCorrect === true).length
    const wrong = sessionAttempts.filter((attempt) => attempt.result.isCorrect === false).length
    const graded = correct + wrong
    const report = {
      sessionId,
      questionCount: session.questions.length,
      attempts: sessionAttempts.length,
      correct,
      wrong,
      accuracy: graded ? Math.round((correct / graded) * 100) : 0,
      elapsedMs: sessionAttempts.reduce((sum, attempt) => sum + Math.max(0, attempt.input.elapsedMs), 0),
    }
    delete state.activeSessions[ownerProfileId]
    saveState()
    return report
  },

  async submitAttempt(input: SubmitAttemptInput): Promise<AttemptResult> {
    const [ownerProfileId, session] = findActiveSession(input.sessionId)
    if (input.profileId !== ownerProfileId) throw new Error('场次不属于当前学习档案')
    if (!session.questions.some(({ questionId }) => questionId === input.questionId)) {
      throw new Error('题目不属于当前刷题场次')
    }
    const raw = legacySeed.questions.find((question) => question.id === input.questionId)
    if (!raw) throw new Error('题目不存在')
    const automatic = checkAnswer({ questionType: raw.questionType as Question['questionType'], answer: raw.answer }, input.userAnswer)
    const isCorrect = input.manualCorrect ?? automatic
    const key = progressKey(input.profileId, input.questionId)
    const progress = { ...(state.progress[key] ?? emptyProgress()) }
    progress.attempts += 1
    progress.lastReviewedAt = new Date().toISOString()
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
    const result: AttemptResult = {
      attemptId: crypto.randomUUID(),
      isCorrect,
      gradingMethod: input.manualCorrect !== undefined ? 'manual' : automatic === null ? 'pending' : 'automatic',
      answer: raw.answer,
      answerStatus: raw.answerStatus,
      explanation: raw.analysis,
      progress,
    }
    state.attempts[result.attemptId] = { input, result }
    saveState()
    return result
  },

  async overrideAttempt(input: OverrideAttemptInput): Promise<AttemptResult> {
    const attempt = state.attempts[input.attemptId]
    if (!attempt) throw new Error('找不到需要改判的作答记录')
    const [ownerProfileId] = findActiveSession(attempt.input.sessionId)
    if (attempt.input.profileId !== ownerProfileId) throw new Error('场次不属于当前学习档案')
    const key = progressKey(attempt.input.profileId, attempt.input.questionId)
    const progress = { ...(state.progress[key] ?? emptyProgress()) }
    progress.lastReviewedAt = new Date().toISOString()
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
    attempt.result = { ...attempt.result, isCorrect: input.isCorrect, gradingMethod: 'manual', progress }
    saveState()
    return attempt.result
  },

  async setProgressStatus(profileId: string, questionId: string, status: ProgressStatus): Promise<Progress> {
    const key = progressKey(profileId, questionId)
    state.progress[key] = { ...emptyProgress(), ...(state.progress[key] ?? {}), status }
    saveState()
    return state.progress[key]
  },

  // ── Import mock methods ──

  async createImportJob(_input: CreateImportJobInput): Promise<ImportJobDto> {
    const mockCandidates: ImportCandidateDto[] = [
      {
        id: 'candidate-1', importJobId: 'job-mock', ordinal: 0, remoteId: 'q-1',
        questionType: 'single_choice', supported: true, stem: '中国的首都是哪里？',
        options: ['北京', '上海', '广州', '深圳'], answer: 'A', answerConfidence: 'official',
        analysis: '北京是中华人民共和国的首都。', diagnostics: [], decision: 'pending',
        duplicateOfQuestionId: null,
      },
      {
        id: 'candidate-2', importJobId: 'job-mock', ordinal: 1, remoteId: 'q-2',
        questionType: 'multiple_choice', supported: true, stem: '以下哪些是哺乳动物？',
        options: ['狗', '猫', '蛇', '鲸鱼'], answer: 'ABD', answerConfidence: 'official',
        analysis: '蛇是爬行动物，不是哺乳动物。', diagnostics: [], decision: 'pending',
        duplicateOfQuestionId: null,
      },
      {
        id: 'candidate-3', importJobId: 'job-mock', ordinal: 2, remoteId: 'q-3',
        questionType: 'true_false', supported: true, stem: '太阳从西边升起。',
        options: ['对', '错'], answer: 'B', answerConfidence: 'official',
        analysis: null, diagnostics: [], decision: 'pending', duplicateOfQuestionId: null,
      },
    ]
    return {
      id: 'job-mock', profileId: state.activeProfileId, bankId: 'bank-java',
      provider: 'chaoxing', accountId: 'chaoxing-mock',
      stage: 'review', status: 'idle', progress: 100, retryCount: 0,
      diagnostics: null, cancelRequested: false, candidates: mockCandidates,
    }
  },

  async runImportPipeline(_jobId: string): Promise<ImportJobDto> {
    return this.createImportJob({} as CreateImportJobInput)
  },

  async getImportJob(_jobId: string): Promise<ImportJobDto> {
    return this.createImportJob({} as CreateImportJobInput)
  },

  async listImportJobs(_profileId: string): Promise<ImportJobDto[]> {
    return [await this.createImportJob({} as CreateImportJobInput)]
  },

  async updateCandidateDecisions(_input: UpdateCandidateDecisionsInput): Promise<ImportJobDto> {
    const job = await this.createImportJob({} as CreateImportJobInput)
    return { ...job, candidates: job.candidates.map((c) => ({ ...c, decision: 'accepted' })) }
  },

  async commitImportJob(_jobId: string): Promise<ImportJobDto> {
    const job = await this.createImportJob({} as CreateImportJobInput)
    return { ...job, stage: 'completed', status: 'idle' }
  },

  async cancelImportJob(_jobId: string): Promise<ImportJobDto> {
    const job = await this.createImportJob({} as CreateImportJobInput)
    return { ...job, stage: 'cancelled', status: 'idle', cancelRequested: true }
  },

  // ── Chaoxing platform mock methods ──

  async getPlatformAccountStatus(): Promise<PlatformAccountStatus> {
    return browserPlatform.status
  },

  async openChaoxingLogin(): Promise<void> {
    // 浏览器预览没有 WebView 窗口。以前这里静默 resolve，点按钮什么都不发生，
    // 很容易被误认为是桌面端的登录窗口打不开，所以改成显式报错。
    throw new Error('浏览器预览模式没有登录窗口，请在 npm run tauri -- dev 的桌面窗口里登录（此处可用下方手机号快捷登录走演示数据）')
  },

  async completeChaoxingLogin(): Promise<PlatformAccountStatus> {
    browserPlatform.status = connectedStatus('学习通用户')
    return browserPlatform.status
  },

  async quickChaoxingLogin(phone: string, _password: string): Promise<PlatformAccountStatus> {
    browserPlatform.status = connectedStatus(`学习通用户 ${phone.slice(-4)}`, phone.slice(-4))
    return browserPlatform.status
  },

  async discoverChaoxingAccount(): Promise<PlatformAccountStatus> {
    return browserPlatform.status
  },

  async disconnectPlatformAccount(): Promise<PlatformAccountStatus> {
    browserPlatform.status = disconnectedStatus()
    return browserPlatform.status
  },

  async discoverChaoxingCourses(): Promise<RemoteCourse[]> {
    return [
      {
        id: '100-1', courseId: '100', classId: '1', cpi: 'demo-cpi',
        name: 'Java 程序设计', className: '1班', schoolName: '示例大学', sourceCount: 2,
      },
      {
        id: '200-2', courseId: '200', classId: '2', cpi: 'demo-cpi',
        name: '数据结构', className: '2班', schoolName: '示例大学', sourceCount: 1,
      },
    ]
  },

  async discoverChaoxingSelfTests(input: DiscoverSourcesInput): Promise<RemoteSource[]> {
    return [
      {
        id: `chaoxing-self-test-demo-${input.courseId}`, provider: 'chaoxing', courseId: input.courseId,
        remoteKind: 'self_test', title: '第一章 自测', questionCount: 10, remoteUrlRedacted: 'https://mooc1.chaoxing.com/...',
      },
    ]
  },

  async discoverChaoxingAssignments(input: DiscoverSourcesInput): Promise<RemoteSource[]> {
    return [
      {
        id: `chaoxing-assignment-demo-${input.courseId}`, provider: 'chaoxing', courseId: input.courseId,
        remoteKind: 'completed_assignment', title: '第一章 作业（已批阅）', questionCount: 8,
        remoteUrlRedacted: 'https://mooc1.chaoxing.com/...',
      },
    ]
  },
}
