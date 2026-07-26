import { describe, expect, it } from 'vitest'
import {
  canonicalAnswer,
  canonicalKeyAt,
  createOptionPresentation,
  resolveOptionOrder,
  validateOptionOrder,
} from './optionPresentation'

describe('option presentation', () => {
  it('maps a shuffled display position back to the canonical option key', () => {
    const presentation = createOptionPresentation(['A', 'B', 'C', 'D'], true, () => 0)

    expect(validateOptionOrder(['A', 'B', 'C', 'D'], presentation)).toBe(true)
    expect(canonicalKeyAt(presentation, 0)).toBe('B')
  })

  it('keeps a provided session order stable', () => {
    expect(resolveOptionOrder(['A', 'B', 'C'], ['C', 'A', 'B'])).toEqual(['C', 'A', 'B'])
  })

  it('rejects a corrupt saved session order', () => {
    expect(() => resolveOptionOrder(['A', 'B', 'C'], ['A', 'A', 'C'])).toThrow('场次中的选项顺序无效')
  })

  it('maps and sorts multiple displayed selections', () => {
    expect(canonicalAnswer(['C', 'A', 'B'], [0, 2])).toBe('BC')
  })
})
