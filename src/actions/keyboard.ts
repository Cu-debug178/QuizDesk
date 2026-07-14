import type { useQuizStore } from '../stores/quiz'

type QuizStore = ReturnType<typeof useQuizStore>

export function installKeyboardActions(store: QuizStore) {
  const handler = (event: KeyboardEvent) => {
    if (event.isComposing || event.keyCode === 229) return
    const key = event.key.toLowerCase()
    const target = event.target instanceof HTMLElement ? event.target : null
    const editable = target?.matches('input, textarea, select, [contenteditable="true"]') ?? false

    if ((event.ctrlKey || event.metaKey) && key === 'k') {
      event.preventDefault()
      store.commandPaletteOpen = !store.commandPaletteOpen
      return
    }
    if (key === 'escape') {
      store.commandPaletteOpen = false
      store.helpOpen = false
      target?.blur()
      return
    }
    if (store.commandPaletteOpen || store.helpOpen) return
    if (editable) {
      if (key === 'enter' && target?.id === 'fill-answer' && !event.shiftKey) {
        event.preventDefault()
        void store.submit()
      }
      return
    }
    if (key === '?') {
      event.preventDefault()
      store.helpOpen = !store.helpOpen
      return
    }
    if (key === '/') {
      event.preventDefault()
      document.querySelector<HTMLInputElement>('#question-search')?.focus()
      return
    }

    const optionIndex = ['1', '2', '3', '4'].indexOf(key)
    const optionKey = optionIndex >= 0 ? String.fromCharCode(65 + optionIndex) : /^[a-d]$/.test(key) ? key.toUpperCase() : ''
    if (optionKey && store.currentQuestion?.options.some((option) => option.key === optionKey) && !store.revealed) {
      event.preventDefault()
      void store.selectOption(optionKey)
      return
    }

    const actions: Record<string, () => void> = {
      enter: () => store.revealed ? store.next() : void store.submit(),
      j: store.next,
      k: store.previous,
      r: store.reveal,
      c: () => { if (store.revealed) void store.submit(true) },
      x: () => { if (store.revealed) void store.submit(false) },
      m: () => { void store.setStatus('mastered') },
      w: () => { void store.setStatus('weak') },
      e: () => { void store.setStatus('mistake') },
    }
    const action = actions[key]
    if (action) {
      event.preventDefault()
      action()
    }
  }
  window.addEventListener('keydown', handler)
  return () => window.removeEventListener('keydown', handler)
}
