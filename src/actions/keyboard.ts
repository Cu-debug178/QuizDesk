import type { useQuizStore } from '../stores/quiz'
import {
  defaultKeyBindings,
  isActionId,
} from '../features/shortcuts/actionRegistry'
import type { ActionContext, ActionId } from '../features/shortcuts/actionRegistry'
import { installKeyboardDispatcher } from '../features/shortcuts/keyboardDispatcher'

type QuizStore = ReturnType<typeof useQuizStore>

function bindingsFor(store: QuizStore) {
  const overrides = Object.fromEntries(
    Object.entries(store.data?.preferences.keyBindings ?? {})
      .filter(([actionId]) => isActionId(actionId)),
  ) as Partial<Record<ActionId, string[]>>
  return { ...defaultKeyBindings, ...overrides }
}

function currentContext(store: QuizStore): ActionContext {
  if (store.commandPaletteOpen || store.helpOpen) return 'overlay'
  return store.revealed ? 'quiz-revealed' : 'quiz-answering'
}

function closeTopOverlay(store: QuizStore) {
  if (store.commandPaletteOpen) {
    store.commandPaletteOpen = false
    return true
  }
  if (store.helpOpen) {
    store.helpOpen = false
    return true
  }
  return false
}

function dispatchStoreAction(store: QuizStore, actionId: ActionId) {
  if (actionId.startsWith('answer.option.')) {
    const displayIndex = Number(actionId.slice('answer.option.'.length)) - 1
    const option = store.currentQuestion?.options[displayIndex]
    if (option) void store.selectOption(option.key)
    return
  }

  switch (actionId) {
    case 'quiz.primary':
      if (store.revealed) void store.next()
      else void store.submit()
      break
    case 'quiz.next':
      void store.next()
      break
    case 'quiz.previous':
      store.previous()
      break
    case 'quiz.reveal':
      store.reveal()
      break
    case 'grade.correct':
      void store.submit(true)
      break
    case 'grade.wrong':
      void store.submit(false)
      break
    case 'progress.mastered':
      void store.setStatus('mastered')
      break
    case 'progress.weak':
      void store.setStatus('weak')
      break
    case 'progress.mistake':
      void store.setStatus('mistake')
      break
    case 'search.focus':
      document.querySelector<HTMLInputElement>('#question-search')?.focus()
      break
    case 'commands.toggle':
      store.commandPaletteOpen = !store.commandPaletteOpen
      break
    case 'quiz.stats.toggle':
    case 'quiz.composer.open':
      break
  }
}

export function installKeyboardActions(store: QuizStore) {
  return installKeyboardDispatcher({
    getContext: () => currentContext(store),
    getBindings: () => bindingsFor(store),
    dispatch: (actionId) => dispatchStoreAction(store, actionId),
    closeTopOverlay: () => closeTopOverlay(store),
  })
}
