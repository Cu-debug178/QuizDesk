export type ActionContext = 'global' | 'quiz-answering' | 'quiz-revealed' | 'quiz-any' | 'overlay'

export type ActionId =
  | `answer.option.${1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9}`
  | 'quiz.primary'
  | 'quiz.next'
  | 'quiz.previous'
  | 'quiz.reveal'
  | 'grade.correct'
  | 'grade.wrong'
  | 'progress.mastered'
  | 'progress.weak'
  | 'progress.mistake'
  | 'quiz.stats.toggle'
  | 'quiz.composer.open'
  | 'search.focus'
  | 'commands.toggle'

export type ActionGroup = 'answer' | 'navigation' | 'grading' | 'progress' | 'application'

export interface ActionDefinition {
  id: ActionId
  name: string
  group: ActionGroup
  context: ActionContext
}

const optionActions = Array.from({ length: 9 }, (_, index): ActionDefinition => ({
  id: `answer.option.${index + 1}` as ActionId,
  name: `选择选项位置 ${index + 1}`,
  group: 'answer',
  context: 'quiz-answering',
}))

export const actionDefinitions: readonly ActionDefinition[] = [
  ...optionActions,
  { id: 'quiz.primary', name: '提交或主操作', group: 'navigation', context: 'quiz-any' },
  { id: 'quiz.next', name: '下一题', group: 'navigation', context: 'quiz-any' },
  { id: 'quiz.previous', name: '上一题', group: 'navigation', context: 'quiz-any' },
  { id: 'quiz.reveal', name: '查看答案', group: 'grading', context: 'quiz-answering' },
  { id: 'grade.correct', name: '手动判为正确', group: 'grading', context: 'quiz-revealed' },
  { id: 'grade.wrong', name: '手动判为错误', group: 'grading', context: 'quiz-revealed' },
  { id: 'progress.mastered', name: '标记为掌握', group: 'progress', context: 'quiz-any' },
  { id: 'progress.weak', name: '标记为不熟', group: 'progress', context: 'quiz-any' },
  { id: 'progress.mistake', name: '标记为错题', group: 'progress', context: 'quiz-any' },
  { id: 'quiz.stats.toggle', name: '显示或隐藏统计', group: 'application', context: 'quiz-any' },
  { id: 'quiz.composer.open', name: '打开自定义组题', group: 'application', context: 'global' },
  { id: 'search.focus', name: '聚焦搜索', group: 'application', context: 'global' },
  { id: 'commands.toggle', name: '打开命令面板', group: 'application', context: 'global' },
]

export const defaultKeyBindings: Record<ActionId, string[]> = {
  'answer.option.1': ['A', '1'],
  'answer.option.2': ['B', '2'],
  'answer.option.3': ['C', '3'],
  'answer.option.4': ['D', '4'],
  'answer.option.5': ['5'],
  'answer.option.6': ['6'],
  'answer.option.7': ['7'],
  'answer.option.8': ['8'],
  'answer.option.9': ['9'],
  'quiz.primary': ['Enter'],
  'quiz.next': ['J'],
  'quiz.previous': ['K'],
  'quiz.reveal': ['R'],
  'grade.correct': ['C'],
  'grade.wrong': ['X'],
  'progress.mastered': ['M'],
  'progress.weak': ['W'],
  'progress.mistake': ['E'],
  'quiz.stats.toggle': ['S'],
  'quiz.composer.open': ['F'],
  'search.focus': ['/'],
  'commands.toggle': ['Ctrl+K'],
}

const definitionsById = new Map(actionDefinitions.map((definition) => [definition.id, definition]))

export function isActionId(value: string): value is ActionId {
  return definitionsById.has(value as ActionId)
}

export function getActionDefinition(actionId: ActionId) {
  return definitionsById.get(actionId)!
}

export function contextSpecificity(actionContext: ActionContext, currentContext: ActionContext) {
  if (actionContext === currentContext) return 3
  if (
    actionContext === 'quiz-any'
    && (currentContext === 'quiz-answering' || currentContext === 'quiz-revealed')
  ) return 2
  if (actionContext === 'global' && currentContext !== 'overlay') return 1
  return -1
}

export function contextsOverlap(first: ActionContext, second: ActionContext) {
  const runtimeContexts: ActionContext[] = [
    'global',
    'quiz-answering',
    'quiz-revealed',
    'quiz-any',
    'overlay',
  ]
  return runtimeContexts.some((context) => (
    contextSpecificity(first, context) >= 0 && contextSpecificity(second, context) >= 0
  ))
}
