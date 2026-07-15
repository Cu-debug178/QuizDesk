import { describe, expect, it } from 'vitest'
import { clampStatsRatio } from './ResizableSplitPane.vue'

describe('statistics split ratio', () => {
  it('clamps values to the readable range', () => {
    expect(clampStatsRatio(0.1)).toBe(0.17)
    expect(clampStatsRatio(0.22)).toBe(0.22)
    expect(clampStatsRatio(0.5)).toBe(0.34)
  })
})
