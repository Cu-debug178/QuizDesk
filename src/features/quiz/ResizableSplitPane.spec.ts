import { describe, expect, it } from 'vitest'
import { clampStatsRatio, splitGridTemplate } from './ResizableSplitPane.vue'

describe('statistics split ratio', () => {
  it('clamps values to the readable range', () => {
    expect(clampStatsRatio(0.1)).toBe(0.17)
    expect(clampStatsRatio(0.22)).toBe(0.22)
    expect(clampStatsRatio(0.5)).toBe(0.34)
  })

  it('uses full flex factors so a minimum stats track does not leave unused width', () => {
    expect(splitGridTemplate(0.22)).toBe('minmax(0, 78fr) 12px minmax(240px, 22fr)')
  })
})
