import type { Question, QuizMode } from '../../types/app'

export interface QuizCriteria {
  bankId: string
  sourceFileIds: string[]
  typeLabels: string[]
  keyword: string
  mode: QuizMode
}

export interface QuizComposerCriteria extends QuizCriteria {
  drawCount: number
  randomQuestions: boolean
  shuffleOptions: boolean
}

export function filterQuestions(questions: Question[], criteria: QuizCriteria) {
  const sources = new Set(criteria.sourceFileIds)
  const types = new Set(criteria.typeLabels)
  const needle = criteria.keyword.trim().toLocaleLowerCase()
  if (!sources.size) return []

  return questions.filter((question) => {
    if (question.bankId !== criteria.bankId) return false
    if (!question.sourceFileIds.some((id) => sources.has(id))) return false
    if (types.size && !types.has(question.typeLabel)) return false
    if (
      criteria.mode === 'mistakes'
      && question.progress.wrong === 0
      && !['mistake', 'weak'].includes(question.progress.status)
    ) return false

    const optionText = question.options.map(({ content }) => content).join(' ')
    const haystack = `${question.stem} ${optionText} ${question.source}`.toLocaleLowerCase()
    return !needle || haystack.includes(needle)
  })
}
