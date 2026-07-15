import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { appService } from '../services/appService'
import type { ProfilePreferences } from '../types/app'

const defaultPreferences = (): ProfilePreferences => ({
  statsVisible: true,
  statsRatio: 0.22,
  shuffleOptions: false,
  optionLabels: ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I'],
  keyBindings: {},
})

function clonePreferences(preferences: ProfilePreferences): ProfilePreferences {
  return {
    ...preferences,
    optionLabels: [...preferences.optionLabels],
    keyBindings: Object.fromEntries(
      Object.entries(preferences.keyBindings).map(([actionId, chords]) => [actionId, [...chords]]),
    ),
  }
}

function equalPreferences(first: ProfilePreferences, second: ProfilePreferences) {
  return JSON.stringify(first) === JSON.stringify(second)
}

export const usePreferencesStore = defineStore('preferences', () => {
  const profileId = ref('')
  const persisted = ref<ProfilePreferences>(defaultPreferences())
  const draft = ref<ProfilePreferences>(defaultPreferences())
  const saving = ref(false)
  const error = ref('')
  const dirty = computed(() => !equalPreferences(draft.value, persisted.value))
  let ratioTimer: ReturnType<typeof window.setTimeout> | undefined
  let saveLoop: Promise<void> | null = null

  function hydrate(nextProfileId: string, preferences: ProfilePreferences) {
    if (ratioTimer !== undefined) window.clearTimeout(ratioTimer)
    ratioTimer = undefined
    profileId.value = nextProfileId
    persisted.value = clonePreferences(preferences)
    draft.value = clonePreferences(preferences)
    error.value = ''
  }

  function save() {
    if (!profileId.value) return Promise.resolve()
    if (saveLoop) return saveLoop
    saveLoop = (async () => {
      saving.value = true
      error.value = ''
      try {
        while (profileId.value && dirty.value) {
          const targetProfileId = profileId.value
          const snapshot = clonePreferences(draft.value)
          const saved = await appService.savePreferences({
            profileId: targetProfileId,
            preferences: snapshot,
          })
          if (profileId.value === targetProfileId) persisted.value = clonePreferences(saved)
        }
      } catch (cause) {
        error.value = cause instanceof Error ? cause.message : String(cause)
        throw cause
      } finally {
        saving.value = false
        saveLoop = null
      }
    })()
    return saveLoop
  }

  function setStatsVisible(visible: boolean) {
    draft.value = { ...draft.value, statsVisible: visible }
    void save().catch(() => undefined)
  }

  function setStatsRatio(ratio: number) {
    draft.value = { ...draft.value, statsRatio: ratio }
    if (ratioTimer !== undefined) window.clearTimeout(ratioTimer)
    ratioTimer = window.setTimeout(() => {
      ratioTimer = undefined
      void save().catch(() => undefined)
    }, 150)
  }

  function replaceDraft(preferences: ProfilePreferences) {
    draft.value = clonePreferences(preferences)
  }

  async function flush() {
    if (ratioTimer !== undefined) window.clearTimeout(ratioTimer)
    ratioTimer = undefined
    await save()
  }

  return {
    profileId,
    persisted,
    draft,
    saving,
    error,
    dirty,
    hydrate,
    save,
    flush,
    setStatsVisible,
    setStatsRatio,
    replaceDraft,
  }
})
