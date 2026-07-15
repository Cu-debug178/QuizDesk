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

const configured = (): ProfilePreferences => ({
  ...defaults(),
  keyBindings: {
    'quiz.reveal': ['R', 'V'],
    'answer.option.1': ['A', '1'],
    'quiz.next': ['J'],
  },
})

function withReorderedBindingKeys(preferences: ProfilePreferences): ProfilePreferences {
  return {
    ...preferences,
    keyBindings: Object.fromEntries(Object.entries(preferences.keyBindings).reverse()),
  }
}

beforeEach(() => setActivePinia(createPinia()))
afterEach(() => vi.restoreAllMocks())

describe('profile preferences persistence', () => {
  it('accepts a saved response whose key-binding properties have a different order', async () => {
    const savePreferences = vi.spyOn(appService, 'savePreferences').mockImplementation(async ({ preferences }) => {
      if (savePreferences.mock.calls.length > 1) throw new Error('repeated save after reordered response')
      return withReorderedBindingKeys(preferences)
    })
    const store = usePreferencesStore()
    store.hydrate('profile-default', defaults())
    store.replaceDraft(configured())

    await expect(store.save()).resolves.toBeUndefined()

    expect(savePreferences).toHaveBeenCalledOnce()
    expect(store.dirty).toBe(false)
  })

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

    expect(savedValues.map(({ statsVisible }) => statsVisible)).toEqual([false, true])
    expect(store.persisted.statsVisible).toBe(true)
    expect(savedValues.at(-1)?.statsVisible).toBe(true)
    expect(store.dirty).toBe(false)
  })

  it('keeps chord-array order significant', () => {
    const store = usePreferencesStore()
    const initial = configured()
    store.hydrate('profile-default', initial)

    store.replaceDraft({
      ...initial,
      keyBindings: {
        ...initial.keyBindings,
        'quiz.reveal': ['V', 'R'],
      },
    })

    expect(store.dirty).toBe(true)
  })

  it('keeps option-label order significant', () => {
    const store = usePreferencesStore()
    const initial = configured()
    store.hydrate('profile-default', initial)

    store.replaceDraft({
      ...initial,
      optionLabels: [...initial.optionLabels].reverse(),
    })

    expect(store.dirty).toBe(true)
  })
})
