import { computed } from 'vue'
import { defaultKeyBindings, isActionId } from './actionRegistry'
import type { ActionId } from './actionRegistry'
import { usePreferencesStore } from '../../stores/preferences'

/**
 * 默认键位 + 档案偏好里的用户覆盖，合并成当前生效的快捷键表。
 * QuizView 与 SubjectDetailView 共用同一份实现，避免两处各自漂移。
 */
export function useResolvedBindings() {
  const preferences = usePreferencesStore()
  return computed<Partial<Record<ActionId, string[]>>>(() => {
    const overrides: Partial<Record<ActionId, string[]>> = {}
    for (const [actionId, chords] of Object.entries(preferences.draft.keyBindings)) {
      if (isActionId(actionId)) overrides[actionId] = chords
    }
    return { ...defaultKeyBindings, ...overrides }
  })
}
