import { describe, expect, it } from 'vitest'
import { bootstrapSchema, keyChordSchema, parseReportSchema, platformAccountSchema, profilePreferencesSchema, remoteQuestionSchema } from './app'
import type { SessionQuestionInput } from './app'

function validBootstrap() {
  return {
    profiles: [{ id: 'profile-default', name: '默认档案', isActive: true }],
    activeProfileId: 'profile-default',
    subjects: [{
      id: 'subject-java', name: 'Java', description: 'Java 相关题库', accent: '#19764d',
      sortOrder: 0, questionCount: 1, sourceCount: 1, bankCount: 1,
    }],
    banks: [{
      id: 'bank-java-web', subjectId: 'subject-java', name: 'Java Web 原始题库',
      description: '', questionCount: 1,
    }],
    sources: [{ id: 'source-1', originalName: '线上测试1.mhtml', sourceType: 'mhtml', questionCount: 1 }],
    questions: [{
      id: 'question-1', legacyId: 'question-1', bankId: 'bank-java-web', source: '线上测试1',
      sourceType: 'mhtml', sourceFileIds: ['source-1'], originalNumber: 1,
      questionType: 'single_choice', typeLabel: '单选题', score: 1, stem: '示例题目',
      options: [{ key: 'A', content: 'A. 正确选项' }, { key: 'B', content: 'B. 错误选项' }],
      answer: 'A', answerStatus: 'official', studentAnswer: '', analysis: '',
      progress: { attempts: 0, correct: 0, wrong: 0, consecutiveCorrect: 0, status: 'new', lastReviewedAt: null },
    }],
    preferences: {
      statsVisible: true, statsRatio: 0.22, shuffleOptions: false,
      optionLabels: ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I'], keyBindings: {},
    },
    activeSession: null,
    stats: { attempts: 0, correct: 0, wrong: 0, accuracy: null, mastered: 0, weak: 0, mistakes: 0, dueReviews: 0 },
    sourceFileCount: 1,
    duplicateGroupCount: 0,
  }
}

describe('application contracts', () => {
  it('accepts the complete multi-subject bootstrap contract', () => {
    expect(bootstrapSchema.parse(validBootstrap()).subjects[0]?.id).toBe('subject-java')
  })

  it('rejects an unsafe stats ratio', () => {
    expect(() => profilePreferencesSchema.parse({
      ...validBootstrap().preferences,
      statsRatio: 0.9,
    })).toThrow()
  })

  it('requires nine unique option labels', () => {
    expect(() => profilePreferencesSchema.parse({
      ...validBootstrap().preferences,
      optionLabels: ['A', 'A', 'C', 'D', 'E', 'F', 'G', 'H', 'I'],
    })).toThrow()
  })

  it('requires stable source ids for every question', () => {
    const value = validBootstrap()
    value.questions[0]!.sourceFileIds = []
    expect(() => bootstrapSchema.parse(value)).toThrow()
  })

  it('rejects a non-object keybinding payload', () => {
    expect(() => profilePreferencesSchema.parse({
      ...validBootstrap().preferences,
      keyBindings: [],
    })).toThrow()
  })

  it('exports the bounded key chord contract', () => {
    const sessionQuestion: SessionQuestionInput = { questionId: 'question-1', optionOrder: ['B', 'A'] }

    expect(keyChordSchema.parse('Ctrl+Enter')).toBe('Ctrl+Enter')
    expect(() => keyChordSchema.parse('')).toThrow()
    expect(sessionQuestion.optionOrder).toEqual(['B', 'A'])
  })

  it('preserves the nullable last reviewed timestamp', () => {
    const value = validBootstrap()
    const timestamp = '2026-07-15 10:00:00'
    const parsed = bootstrapSchema.parse({
      ...value,
      questions: [{
        ...value.questions[0]!,
        progress: { ...value.questions[0]!.progress, lastReviewedAt: timestamp },
      }],
    })

    expect(parsed.questions[0]?.progress.lastReviewedAt).toBe(timestamp)
  })
})

describe('platform import contracts', () => {
  it('platformAccountSchema rejects an unknown provider', () => {
    expect(() => platformAccountSchema.parse({
      id: 'a1', provider: 'unknown_platform', displayName: '用户', authMethod: 'webview',
      status: 'connected', lastAuthenticatedAt: null,
    })).toThrow()
  })

  it('platformAccountSchema rejects an unknown status', () => {
    expect(() => platformAccountSchema.parse({
      id: 'a1', provider: 'chaoxing', displayName: '用户', authMethod: 'webview',
      status: 'banned', lastAuthenticatedAt: null,
    })).toThrow()
  })

  it('remoteQuestionSchema rejects unsupported types disguised as fill_blank', () => {
    const result = remoteQuestionSchema.safeParse({
      remoteId: 'r1', sourceId: 's1', ordinal: 1,
      questionType: 'short_answer', supported: true,
      stem: '题干', options: [],
      answer: null, answerConfidence: 'missing',
      analysis: null, diagnostics: [], rawLocation: 'course/1',
    })
    expect(result.success).toBe(false)
  })

  it('remoteQuestionSchema accepts a supported fill_blank', () => {
    const result = remoteQuestionSchema.safeParse({
      remoteId: 'r1', sourceId: 's1', ordinal: 1,
      questionType: 'fill_blank', supported: true,
      stem: '题干', options: [],
      answer: '答案', answerConfidence: 'official',
      analysis: null, diagnostics: [], rawLocation: 'course/1',
    })
    expect(result.success).toBe(true)
  })

  it('parseReportSchema validates quantity conservation', () => {
    const valid = {
      parserVersion: '1.0.0', snapshotSha256: 'abc', sourceQuestionCount: 2,
      completeQuestions: [
        { remoteId: 'q1', sourceId: 's1', ordinal: 1, questionType: 'single_choice', supported: true,
          stem: 'stem', options: ['A. opt'], answer: 'A', answerConfidence: 'official',
          analysis: null, diagnostics: [], rawLocation: 'c/1' },
      ],
      partialQuestions: [],
      unsupportedQuestions: [
        { remoteId: 'q2', sourceId: 's1', ordinal: 2, questionType: 'short_answer', supported: false,
          stem: 'stem', options: [], answer: null, answerConfidence: 'missing',
          analysis: null, diagnostics: [], rawLocation: 'c/2' },
      ],
      diagnostics: [],
    }
    expect(parseReportSchema.safeParse(valid).success).toBe(true)
  })

  it('parseReportSchema rejects report with mismatched question count', () => {
    const invalid = {
      parserVersion: '1.0.0', snapshotSha256: 'abc', sourceQuestionCount: 3,
      completeQuestions: [],
      partialQuestions: [],
      unsupportedQuestions: [],
      diagnostics: [],
    }
    expect(() => parseReportSchema.parse(invalid)).toThrow()
  })

  it('remoteQuestionSchema requires a stable remote id', () => {
    expect(() => remoteQuestionSchema.parse({
      remoteId: '', sourceId: 's1', ordinal: 1, questionType: 'single_choice', supported: true,
      stem: 'stem', options: ['A. opt'], answer: 'A', answerConfidence: 'official',
      analysis: null, diagnostics: [], rawLocation: 'c/1',
    })).toThrow()
  })

  it('remoteQuestionSchema requires a raw location', () => {
    expect(() => remoteQuestionSchema.parse({
      remoteId: 'r1', sourceId: 's1', ordinal: 1, questionType: 'single_choice', supported: true,
      stem: 'stem', options: ['A. opt'], answer: 'A', answerConfidence: 'official',
      analysis: null, diagnostics: [], rawLocation: '',
    })).toThrow()
  })
})
