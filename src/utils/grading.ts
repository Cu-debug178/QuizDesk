import type { Question } from '../types/app'

export function normalizeFreeAnswer(value: string): string {
  return value
    .toLowerCase()
    .replace(/[“”]/g, '"')
    .replace(/[‘’]/g, "'")
    .replace(/[：]/g, ':')
    .replace(/[；]/g, ';')
    .replace(/[，]/g, ',')
    .replace(/[。．]/g, '.')
    .replace(/\s+/g, '')
    .replace(/^[;,.，；。]+|[;,.，；。]+$/g, '')
}

export function answerCandidates(answer: string): string[] {
  const cleaned = answer.replace(/\(\d+\)\s*/g, ' ').replace(/（\d+）\s*/g, ' ').trim()
  return [...new Set([
    cleaned,
    ...cleaned.split(/[；;\n、]/),
  ].map((part) => part.trim()).filter(Boolean))]
}

export function checkAnswer(question: Pick<Question, 'questionType' | 'answer'>, userAnswer: string): boolean | null {
  if (!question.answer.trim()) return null
  if (question.questionType === 'true_false') {
    return normalizeJudge(userAnswer) === normalizeJudge(question.answer)
  }
  if (question.questionType === 'single_choice' || question.questionType === 'multiple_choice') {
    const expected = letters(question.answer)
    return expected.length > 0 && expected === letters(userAnswer)
  }
  const actual = normalizeFreeAnswer(userAnswer)
  return answerCandidates(question.answer).some((candidate) => normalizeFreeAnswer(candidate) === actual)
}

function normalizeJudge(value: string): string {
  const normalized = value.trim().toLowerCase()
  if (['对', '正确', 'true', 't'].includes(normalized)) return '对'
  if (['错', '错误', 'false', 'f'].includes(normalized)) return '错'
  return normalized
}

function letters(value: string): string {
  return [...new Set(value.toUpperCase().replace(/[^A-Z]/g, '').split(''))].sort().join('')
}
