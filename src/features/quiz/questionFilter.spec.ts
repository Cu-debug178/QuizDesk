import { describe, expect, it } from 'vitest'
import type { Question } from '../../types/app'
import { filterQuestions } from './questionFilter'

const progress = {
  attempts: 0,
  correct: 0,
  wrong: 0,
  consecutiveCorrect: 0,
  status: 'new' as const,
  lastReviewedAt: null,
}

function question(
  id: string,
  sourceFileIds: string[],
  typeLabel = '单选题',
  stem = id,
): Question {
  return {
    id,
    legacyId: id,
    bankId: 'bank-java-web',
    source: sourceFileIds.join(' '),
    sourceType: 'mhtml',
    sourceFileIds,
    originalNumber: 1,
    questionType: typeLabel === '判断题' ? 'true_false' : 'single_choice',
    typeLabel,
    score: 1,
    stem,
    options: [
      { key: 'A', content: 'Alpha option' },
      { key: 'B', content: 'Beta option' },
    ],
    answer: 'A',
    answerStatus: 'official',
    studentAnswer: '',
    analysis: '',
    progress: { ...progress },
  }
}

const fixtures = [
  question('q1', ['source-1'], '单选题', 'Servlet lifecycle'),
  question('q2', ['source-2'], '判断题', 'HTTP session'),
  question('q12', ['source-1', 'source-2'], '单选题', 'Shared session cookie'),
  question('q3', ['source-3'], '单选题', 'Unrelated JDBC'),
]

const baseCriteria = {
  bankId: 'bank-java-web',
  sourceFileIds: ['source-1', 'source-2'],
  typeLabels: [] as string[],
  keyword: '',
  mode: 'quiz' as const,
}

describe('filterQuestions', () => {
  it('matches the union of selected sources inside one bank', () => {
    const result = filterQuestions(fixtures, baseCriteria)

    expect(result.map(({ id }) => id)).toEqual(['q1', 'q2', 'q12'])
  })

  it('intersects source selection with type and keyword filters', () => {
    const result = filterQuestions(fixtures, {
      ...baseCriteria,
      typeLabels: ['单选题'],
      keyword: 'session',
    })

    expect(result.map(({ id }) => id)).toEqual(['q12'])
  })

  it('returns no questions when no sources are selected', () => {
    expect(filterQuestions(fixtures, { ...baseCriteria, sourceFileIds: [] })).toEqual([])
  })
})
