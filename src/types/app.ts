import { z } from 'zod'

export const progressSchema = z.object({
  attempts: z.number().int().nonnegative(),
  correct: z.number().int().nonnegative(),
  wrong: z.number().int().nonnegative(),
  consecutiveCorrect: z.number().int().nonnegative(),
  status: z.enum(['new', 'mastered', 'weak', 'mistake']),
  lastReviewedAt: z.string().nullable(),
})

export const profileSchema = z.object({ id: z.string(), name: z.string(), isActive: z.boolean() })
export const subjectSchema = z.object({
  id: z.string(),
  name: z.string(),
  description: z.string(),
  accent: z.string().regex(/^#[0-9a-f]{6}$/i),
  sortOrder: z.number().int(),
  questionCount: z.number().int().nonnegative(),
  sourceCount: z.number().int().nonnegative(),
  bankCount: z.number().int().nonnegative(),
})
export const bankSchema = z.object({
  id: z.string(), subjectId: z.string(), name: z.string(), description: z.string(),
  questionCount: z.number().int().nonnegative(),
})
export const sourceSummarySchema = z.object({
  id: z.string(), originalName: z.string(), sourceType: z.string(), questionCount: z.number().int().nonnegative(),
})
export const optionSchema = z.object({ key: z.string(), content: z.string() })
export const questionSchema = z.object({
  id: z.string(),
  legacyId: z.string(),
  bankId: z.string(),
  source: z.string(),
  sourceType: z.string(),
  sourceFileIds: z.array(z.string()).min(1),
  originalNumber: z.number().int(),
  questionType: z.enum(['single_choice', 'multiple_choice', 'true_false', 'fill_blank']),
  typeLabel: z.string(),
  score: z.number().nullable(),
  stem: z.string(),
  options: z.array(optionSchema),
  answer: z.string(),
  answerStatus: z.enum(['official', 'student_marked_unverified', 'missing', 'reviewed']),
  studentAnswer: z.string(),
  analysis: z.string(),
  progress: progressSchema,
})

export const keyChordSchema = z.string().min(1).max(80)

export const profilePreferencesSchema = z.object({
  statsVisible: z.boolean(),
  statsRatio: z.number().min(0.17).max(0.34),
  shuffleOptions: z.boolean(),
  optionLabels: z.array(z.string().trim().min(1).max(4)).length(9)
    .refine((labels) => new Set(labels.map((label) => label.toLocaleLowerCase())).size === labels.length, {
      message: '选项标记忽略大小写后必须唯一',
    }),
  keyBindings: z.record(z.string(), z.array(keyChordSchema)),
})

export const sessionQuestionSchema = z.object({
  questionId: z.string(),
  optionOrder: z.array(z.string()),
})

export const activeSessionSchema = z.object({
  id: z.string(),
  bankId: z.string(),
  mode: z.enum(['quiz', 'study', 'mistakes']),
  currentPosition: z.number().int().nonnegative(),
  questions: z.array(sessionQuestionSchema).min(1),
})

export const profileStatsSchema = z.object({
  attempts: z.number().int().nonnegative(),
  correct: z.number().int().nonnegative(),
  wrong: z.number().int().nonnegative(),
  accuracy: z.number().int().min(0).max(100).nullable(),
  mastered: z.number().int().nonnegative(),
  weak: z.number().int().nonnegative(),
  mistakes: z.number().int().nonnegative(),
  dueReviews: z.number().int().nonnegative(),
})

export const bootstrapSchema = z.object({
  profiles: z.array(profileSchema),
  activeProfileId: z.string(),
  subjects: z.array(subjectSchema),
  banks: z.array(bankSchema),
  sources: z.array(sourceSummarySchema),
  questions: z.array(questionSchema),
  preferences: profilePreferencesSchema,
  activeSession: activeSessionSchema.nullable(),
  stats: profileStatsSchema,
  sourceFileCount: z.number().int().nonnegative(),
  duplicateGroupCount: z.number().int().nonnegative(),
})

export const sessionSchema = z.object({
  id: z.string(),
  questionCount: z.number().int().positive(),
})

export const attemptResultSchema = z.object({
  attemptId: z.string(),
  isCorrect: z.boolean().nullable(),
  gradingMethod: z.enum(['automatic', 'manual', 'pending']),
  answer: z.string(),
  answerStatus: z.string(),
  explanation: z.string(),
  progress: progressSchema,
})

export const sessionReportSchema = z.object({
  sessionId: z.string(),
  questionCount: z.number().int().nonnegative(),
  attempts: z.number().int().nonnegative(),
  correct: z.number().int().nonnegative(),
  wrong: z.number().int().nonnegative(),
  accuracy: z.number().int().min(0).max(100),
  elapsedMs: z.number().int().nonnegative(),
})

export const providerSchema = z.enum(['chaoxing'])
export const accountStatusSchema = z.enum(['connected', 'expired', 'disconnected'])
export const remoteSourceKindSchema = z.enum(['self_test', 'completed_assignment', 'published_exam'])
export const answerConfidenceSchema = z.enum(['official', 'student_marked_unverified', 'missing'])
export const importStageSchema = z.enum([
  'queued', 'authenticating', 'discovering', 'fetching', 'parsing',
  'review', 'importing', 'completed', 'failed', 'cancelling', 'cancelled',
])
export const candidateDecisionSchema = z.enum(['pending', 'accepted', 'rejected'])

export const platformAccountSchema = z.object({
  id: z.string(),
  provider: providerSchema,
  displayName: z.string(),
  usernameHint: z.string().nullable(),
  authMethod: z.string(),
  status: accountStatusSchema,
  lastAuthenticatedAt: z.string().nullable(),
})

export const platformAccountStatusSchema = z.object({
  id: z.string(),
  provider: z.string(),
  displayName: z.string(),
  usernameHint: z.string().nullable(),
  status: z.string(),
  lastAuthenticatedAt: z.string().nullable(),
})

export const remoteCourseSchema = z.object({
  id: z.string(),
  courseId: z.string(),
  classId: z.string(),
  cpi: z.string(),
  name: z.string(),
  className: z.string().nullable(),
  schoolName: z.string().nullable(),
  sourceCount: z.number().int().nonnegative(),
})

export const remoteSourceSchema = z.object({
  id: z.string(),
  provider: providerSchema,
  courseId: z.string(),
  remoteKind: remoteSourceKindSchema,
  title: z.string(),
  questionCount: z.number().int().nonnegative().nullable(),
  remoteUrlRedacted: z.string(),
})

const supportedQuestionTypes = ['single_choice', 'multiple_choice', 'true_false', 'fill_blank'] as const

export const remoteQuestionSchema = z.object({
  remoteId: z.string().min(1),
  sourceId: z.string().min(1),
  ordinal: z.number().int().nonnegative(),
  questionType: z.string(),
  supported: z.boolean(),
  stem: z.string(),
  options: z.array(z.string()),
  answer: z.string().nullable(),
  answerConfidence: answerConfidenceSchema,
  analysis: z.string().nullable(),
  diagnostics: z.array(z.string()),
  rawLocation: z.string().min(1),
}).refine(
  ({ supported, questionType }) => {
    if (supported && !(supportedQuestionTypes as readonly string[]).includes(questionType)) return false
    return true
  },
  { message: '不支持的题型不能伪装为已支持题型' },
)

export const parseReportSchema = z.object({
  parserVersion: z.string().min(1),
  snapshotSha256: z.string().min(1),
  sourceQuestionCount: z.number().int().nonnegative(),
  completeQuestions: z.array(remoteQuestionSchema),
  partialQuestions: z.array(remoteQuestionSchema),
  unsupportedQuestions: z.array(remoteQuestionSchema),
  diagnostics: z.array(z.string()),
}).refine(
  ({ sourceQuestionCount, completeQuestions, partialQuestions, unsupportedQuestions }) => {
    return sourceQuestionCount === completeQuestions.length + partialQuestions.length + unsupportedQuestions.length
  },
  { message: '源题目数量必须等于解析出的各类题目数量之和' },
)

export const importSourceInputSchema = z.object({
  id: z.string(),
  courseId: z.string(),
  classId: z.string(),
  cpi: z.string(),
  remoteKind: z.string(),
  title: z.string(),
  questionCount: z.number().int().nonnegative().nullable(),
  remoteUrlRedacted: z.string(),
})

export const createImportJobInputSchema = z.object({
  profileId: z.string(),
  bankId: z.string(),
  accountId: z.string(),
  provider: providerSchema,
  sources: z.array(importSourceInputSchema).min(1),
})

export const importCandidateDtoSchema = z.object({
  id: z.string(),
  importJobId: z.string(),
  ordinal: z.number().int().nonnegative(),
  remoteId: z.string(),
  questionType: z.string(),
  supported: z.boolean(),
  stem: z.string(),
  options: z.array(z.string()),
  answer: z.string().nullable(),
  answerConfidence: z.string(),
  analysis: z.string().nullable(),
  diagnostics: z.array(z.string()),
  decision: z.string(),
  duplicateOfQuestionId: z.string().nullable(),
})

export const importJobDtoSchema = z.object({
  id: z.string(),
  profileId: z.string(),
  bankId: z.string(),
  provider: z.string().nullable(),
  accountId: z.string().nullable(),
  stage: z.string(),
  status: z.string(),
  progress: z.number().int().nonnegative(),
  retryCount: z.number().int().nonnegative(),
  diagnostics: z.array(z.string()).nullable(),
  cancelRequested: z.boolean(),
  candidates: z.array(importCandidateDtoSchema),
})

export const candidateDecisionInputSchema = z.object({
  candidateId: z.string(),
  decision: z.string(),
})

export const updateCandidateDecisionsInputSchema = z.object({
  jobId: z.string(),
  decisions: z.array(candidateDecisionInputSchema),
})

export type Progress = z.infer<typeof progressSchema>
export type Profile = z.infer<typeof profileSchema>
export type Subject = z.infer<typeof subjectSchema>
export type Bank = z.infer<typeof bankSchema>
export type SourceSummary = z.infer<typeof sourceSummarySchema>
export type Question = z.infer<typeof questionSchema>
export type KeyChord = z.infer<typeof keyChordSchema>
export type ProfilePreferences = z.infer<typeof profilePreferencesSchema>
export type SessionQuestion = z.infer<typeof sessionQuestionSchema>
export type SessionQuestionInput = SessionQuestion
export type ActiveSession = z.infer<typeof activeSessionSchema>
export type ProfileStats = z.infer<typeof profileStatsSchema>
export type Bootstrap = z.infer<typeof bootstrapSchema>
export type Session = z.infer<typeof sessionSchema>
export type AttemptResult = z.infer<typeof attemptResultSchema>
export type SessionReport = z.infer<typeof sessionReportSchema>

export interface StartSessionInput {
  profileId: string
  bankId: string
  mode: QuizMode
  replaceActive: boolean
  questions: SessionQuestionInput[]
}

export interface SavePreferencesInput {
  profileId: string
  preferences: ProfilePreferences
}

export interface SetSessionPositionInput {
  sessionId: string
  profileId: string
  position: number
}

export interface SubmitAttemptInput {
  sessionId: string
  profileId: string
  questionId: string
  userAnswer: string
  elapsedMs: number
  manualCorrect?: boolean
}

export interface OverrideAttemptInput {
  attemptId: string
  isCorrect: boolean
}

export type QuizMode = 'quiz' | 'study' | 'mistakes'
export type ProgressStatus = Progress['status']
export type Provider = z.infer<typeof providerSchema>
export type AccountStatus = z.infer<typeof accountStatusSchema>
export type RemoteSourceKind = z.infer<typeof remoteSourceKindSchema>
export type AnswerConfidence = z.infer<typeof answerConfidenceSchema>
export type ImportStage = z.infer<typeof importStageSchema>
export type CandidateDecision = z.infer<typeof candidateDecisionSchema>
export type PlatformAccount = z.infer<typeof platformAccountSchema>
export type PlatformAccountStatus = z.infer<typeof platformAccountStatusSchema>
export type RemoteCourse = z.infer<typeof remoteCourseSchema>
export type RemoteSource = z.infer<typeof remoteSourceSchema>
export type RemoteQuestion = z.infer<typeof remoteQuestionSchema>
export type ParseReport = z.infer<typeof parseReportSchema>
export type ImportSourceInput = z.infer<typeof importSourceInputSchema>
export type CreateImportJobInput = z.infer<typeof createImportJobInputSchema>
export type ImportJobDto = z.infer<typeof importJobDtoSchema>
export type ImportCandidateDto = z.infer<typeof importCandidateDtoSchema>
export type CandidateDecisionInput = z.infer<typeof candidateDecisionInputSchema>
export type UpdateCandidateDecisionsInput = z.infer<typeof updateCandidateDecisionsInputSchema>
