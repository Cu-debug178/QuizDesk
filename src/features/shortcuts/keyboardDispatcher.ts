import {
  actionDefinitions,
  contextSpecificity,
  isActionId,
} from './actionRegistry'
import type { ActionContext, ActionId } from './actionRegistry'
import { keyChordFromEvent, normalizeKeyChord } from './keybindingValidation'

export interface KeyboardDispatcherOptions {
  getContext: () => ActionContext
  getBindings: () => Partial<Record<ActionId, string[]>>
  dispatch: (actionId: ActionId) => void
  closeTopOverlay?: () => boolean
}

function editableTarget(target: EventTarget | null) {
  if (!(target instanceof Element)) return null
  return target.closest('input, textarea, select, [contenteditable="true"]')
}

function isFillAnswerEnter(event: KeyboardEvent, editable: Element | null) {
  return editable?.id === 'fill-answer'
    && event.key === 'Enter'
    && !event.ctrlKey
    && !event.altKey
    && !event.shiftKey
    && !event.metaKey
}

export function installKeyboardDispatcher(options: KeyboardDispatcherOptions) {
  const handler = (event: KeyboardEvent) => {
    if (event.isComposing || event.keyCode === 229) return

    if (event.key === 'Escape') {
      if (options.closeTopOverlay?.()) event.preventDefault()
      return
    }

    const editable = editableTarget(event.target)
    if (editable) {
      if (isFillAnswerEnter(event, editable)) {
        event.preventDefault()
        options.dispatch('quiz.primary')
      }
      return
    }

    const chord = keyChordFromEvent(event)
    if (!chord) return
    const currentContext = options.getContext()
    const bindings = options.getBindings()
    const candidates = actionDefinitions
      .map((definition, registryIndex) => ({
        definition,
        registryIndex,
        specificity: contextSpecificity(definition.context, currentContext),
      }))
      .filter(({ definition, specificity }) => {
        if (specificity < 0 || !isActionId(definition.id)) return false
        return (bindings[definition.id] ?? []).some((binding) => normalizeKeyChord(binding) === chord)
      })
      .sort((first, second) => (
        second.specificity - first.specificity || first.registryIndex - second.registryIndex
      ))

    const match = candidates[0]
    if (!match) return
    event.preventDefault()
    options.dispatch(match.definition.id)
  }

  window.addEventListener('keydown', handler)
  return () => window.removeEventListener('keydown', handler)
}
