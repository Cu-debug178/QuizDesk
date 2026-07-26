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

/** 题目的关键字检索文本。组题抽屉每敲一个字都要全量过滤，调用方可预先缓存。 */
export function questionHaystack(question: Question) {
  const optionText = question.options.map(({ content }) => content).join(' ')
  return `${question.stem} ${optionText} ${question.source}`.toLocaleLowerCase()
}

export function filterQuestions(
  questions: Question[],
  criteria: QuizCriteria,
  haystacks?: ReadonlyMap<string, string>,
) {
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
    if (!needle) return true

    const haystack = haystacks?.get(question.id) ?? questionHaystack(question)
    return haystack.includes(needle)
  })
}
