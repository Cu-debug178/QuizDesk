import { z } from 'zod'

export const progressSchema = z.object({
  attempts: z.number().int().nonnegative(),
  correct: z.number().int().nonnegative(),
  wrong: z.number().int().nonnegative(),
  consecutiveCorrect: z.number().int().nonnegative(),
  status: z.enum(['new', 'mastered', 'weak', 'mistake']),
})

export const profileSchema = z.object({ id: z.string(), name: z.string(), isActive: z.boolean() })
export const bankSchema = z.object({
  id: z.string(), name: z.string(), description: z.string(), questionCount: z.number().int(),
})
export const optionSchema = z.object({ key: z.string(), content: z.string() })
export const questionSchema = z.object({
  id: z.string(),
  legacyId: z.string(),
  bankId: z.string(),
  source: z.string(),
  sourceType: z.string(),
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

export const bootstrapSchema = z.object({
  profiles: z.array(profileSchema),
  activeProfileId: z.string(),
  banks: z.array(bankSchema),
  questions: z.array(questionSchema),
  sourceFileCount: z.number().int(),
  duplicateGroupCount: z.number().int(),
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
export type Bank = z.infer<typeof bankSchema>
export type Question = z.infer<typeof questionSchema>
export type Bootstrap = z.infer<typeof bootstrapSchema>
export type AttemptResult = z.infer<typeof attemptResultSchema>
export type SessionReport = z.infer<typeof sessionReportSchema>

export interface StartSessionInput {
  profileId: string
  bankId: string
  mode: QuizMode
  questionIds: string[]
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
