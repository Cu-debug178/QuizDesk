import { describe, expect, it } from 'vitest'
import legacySeed from '../../src-tauri/resources/legacy-question-bank.json'
import { answerCandidates, checkAnswer, normalizeFreeAnswer } from './grading'

describe('legacy seed contract', () => {
  it('preserves the audited question bank', () => {
    expect(legacySeed.audit).toMatchObject({
      total: 374,
      uniqueIds: 374,
      sourceFiles: 11,
      duplicateGroups: 24,
      answerStatus: { official: 323, student_marked_unverified: 50, missing: 1 },
    })
  })

  it('keeps the missing official answer unverified', () => {
    const missing = legacySeed.questions.filter((question) => question.answerStatus === 'missing')
    expect(missing).toHaveLength(1)
    expect(missing[0]).toMatchObject({ source: '线上测试2 PDF', number: 25, answer: '', studentAnswer: '(1) 多行' })
  })
})

describe('answer grading', () => {
  it('normalizes choice, judge, and equivalent fill answers', () => {
    expect(checkAnswer({ questionType: 'single_choice', answer: 'C' }, 'c')).toBe(true)
    expect(checkAnswer({ questionType: 'multiple_choice', answer: 'AC' }, 'C, A')).toBe(true)
    expect(checkAnswer({ questionType: 'true_false', answer: '正确' }, '对')).toBe(true)
    expect(checkAnswer({ questionType: 'fill_blank', answer: '(1) executeQuery();executeQuery' }, 'executeQuery')).toBe(true)
  })

  it('returns pending when the source has no answer', () => {
    expect(checkAnswer({ questionType: 'fill_blank', answer: '' }, '多行')).toBeNull()
  })

  it('extracts and normalizes aliases', () => {
    expect(answerCandidates('(1) include;"include"; forward')).toContain('include')
    expect(normalizeFreeAnswer('  SetCharacterEncoding（ ）； ')).toBe('setcharacterencoding（）')
  })
})
