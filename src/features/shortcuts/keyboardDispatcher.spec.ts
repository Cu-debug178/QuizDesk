import { afterEach, describe, expect, it, vi } from 'vitest'
import type { ActionContext, ActionId } from './actionRegistry'
import { installKeyboardDispatcher } from './keyboardDispatcher'

let cleanup: (() => void) | undefined

afterEach(() => {
  cleanup?.()
  cleanup = undefined
  document.body.replaceChildren()
})

function install(options: {
  context?: ActionContext
  bindings?: Partial<Record<ActionId, string[]>>
  dispatch?: (actionId: ActionId) => void
  closeTopOverlay?: () => boolean
} = {}) {
  const dispatch = vi.fn(options.dispatch)
  const closeTopOverlay = vi.fn(options.closeTopOverlay ?? (() => false))
  cleanup = installKeyboardDispatcher({
    getContext: () => options.context ?? 'quiz-answering',
    getBindings: () => options.bindings ?? { 'quiz.primary': ['Enter'] },
    dispatch,
    closeTopOverlay,
  })
  return { dispatch, closeTopOverlay }
}

describe('keyboard dispatcher', () => {
  it('does not dispatch while IME composition is active', () => {
    const { dispatch } = install()

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', isComposing: true }))

    expect(dispatch).not.toHaveBeenCalled()
  })

  it('chooses one highest-specificity action for the current context', () => {
    const { dispatch } = install({
      bindings: {
        'answer.option.2': ['S'],
        'quiz.stats.toggle': ['S'],
      },
    })

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 's' }))

    expect(dispatch).toHaveBeenCalledTimes(1)
    expect(dispatch).toHaveBeenCalledWith('answer.option.2')
  })

  it('ignores editable targets', () => {
    const input = document.createElement('input')
    document.body.append(input)
    const { dispatch } = install()

    input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))

    expect(dispatch).not.toHaveBeenCalled()
  })

  it('allows unmodified Enter from the fill-answer field', () => {
    const input = document.createElement('textarea')
    input.id = 'fill-answer'
    document.body.append(input)
    const { dispatch } = install()

    input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))

    expect(dispatch).toHaveBeenCalledWith('quiz.primary')
  })

  it('uses Escape to close the top overlay without dispatching a saved action', () => {
    const { closeTopOverlay, dispatch } = install({
      context: 'overlay',
      bindings: { 'quiz.previous': ['Escape'] },
      closeTopOverlay: () => true,
    })

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))

    expect(closeTopOverlay).toHaveBeenCalledOnce()
    expect(dispatch).not.toHaveBeenCalled()
  })
})
