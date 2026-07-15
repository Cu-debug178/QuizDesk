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
