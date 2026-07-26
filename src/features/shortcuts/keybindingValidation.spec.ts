import { describe, expect, it } from 'vitest'
import { normalizeKeyChord, validateKeyBindings } from './keybindingValidation'

describe('keybinding validation', () => {
  it('allows the same key in mutually exclusive contexts', () => {
    const result = validateKeyBindings({
      'answer.option.3': ['C'],
      'grade.correct': ['C'],
    })

    expect(result.conflicts).toEqual([])
  })

  it('rejects two actions that overlap while answering', () => {
    const result = validateKeyBindings({
      'quiz.stats.toggle': ['S'],
      'answer.option.2': ['S'],
    })

    expect(result.conflicts).toContainEqual(expect.objectContaining({
      chord: 'S',
      actionIds: ['quiz.stats.toggle', 'answer.option.2'],
    }))
  })

  it('normalizes modifiers in a stable order', () => {
    expect(normalizeKeyChord('shift+ctrl+j')).toBe('Ctrl+Shift+J')
  })

  it('rejects reserved, duplicate, and empty bindings', () => {
    const result = validateKeyBindings({
      'quiz.next': ['Ctrl+W', 'J', 'j', ''],
      'quiz.previous': ['Alt+F4'],
    })

    expect(result.errors.map(({ code }) => code)).toEqual(expect.arrayContaining([
      'reserved',
      'duplicate',
      'empty',
    ]))
  })
})
