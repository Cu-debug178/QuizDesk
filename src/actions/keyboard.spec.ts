import { afterEach, describe, expect, it, vi } from 'vitest'
import { installKeyboardActions } from './keyboard'
import type { useQuizStore } from '../stores/quiz'

function createStore() {
  return {
    commandPaletteOpen: false,
    helpOpen: false,
    currentQuestion: { options: [{ key: 'A' }, { key: 'B' }] },
    revealed: false,
    submit: vi.fn(),
    selectOption: vi.fn(),
    next: vi.fn(),
    previous: vi.fn(),
    reveal: vi.fn(),
    setStatus: vi.fn(),
  } as unknown as ReturnType<typeof useQuizStore>
}

let cleanup: (() => void) | undefined
afterEach(() => cleanup?.())

describe('keyboard action contexts', () => {
  it('ignores Enter while an IME composition is active', () => {
    const store = createStore()
    cleanup = installKeyboardActions(store)
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', isComposing: true }))
    expect(store.submit).not.toHaveBeenCalled()
  })

  it('selects choices with high-frequency keys', () => {
    const store = createStore()
    cleanup = installKeyboardActions(store)
    window.dispatchEvent(new KeyboardEvent('keydown', { key: '1' }))
    expect(store.selectOption).toHaveBeenCalledWith('A')
  })

  it('opens the command palette and closes overlays with Escape', () => {
    const store = createStore()
    cleanup = installKeyboardActions(store)
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true }))
    expect(store.commandPaletteOpen).toBe(true)
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter' }))
    expect(store.submit).not.toHaveBeenCalled()
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))
    expect(store.commandPaletteOpen).toBe(false)
  })
})
