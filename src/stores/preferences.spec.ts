import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { appService } from '../services/appService'
import type { ProfilePreferences } from '../types/app'
import { usePreferencesStore } from './preferences'

const defaults = (): ProfilePreferences => ({
  statsVisible: true,
  statsRatio: 0.22,
  shuffleOptions: false,
  optionLabels: ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I'],
  keyBindings: {},
})

beforeEach(() => setActivePinia(createPinia()))
afterEach(() => vi.restoreAllMocks())

describe('profile preferences persistence', () => {
  it('persists the latest visibility after a rapid toggle', async () => {
    let releaseFirstSave!: () => void
    let markFirstStarted!: () => void
    const firstSaveStarted = new Promise<void>((resolve) => { markFirstStarted = resolve })
    const firstSaveGate = new Promise<void>((resolve) => { releaseFirstSave = resolve })
    const savedValues: ProfilePreferences[] = []
    vi.spyOn(appService, 'savePreferences').mockImplementation(async ({ preferences }) => {
      savedValues.push(preferences)
      if (savedValues.length === 1) {
        markFirstStarted()
        await firstSaveGate
      }
      return preferences
    })
    const store = usePreferencesStore()
    store.hydrate('profile-default', defaults())

    store.setStatsVisible(false)
    await firstSaveStarted
    store.setStatsVisible(true)
    releaseFirstSave()
    await store.flush()

    expect(store.persisted.statsVisible).toBe(true)
    expect(savedValues.at(-1)?.statsVisible).toBe(true)
  })
})
