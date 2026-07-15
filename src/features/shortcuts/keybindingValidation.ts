import {
  contextsOverlap,
  getActionDefinition,
  isActionId,
} from './actionRegistry'
import type { ActionId } from './actionRegistry'

export type KeyBindingMap = Partial<Record<ActionId, string[]>>

export interface KeyBindingConflict {
  chord: string
  actionIds: [ActionId, ActionId]
  actionNames: [string, string]
}

export type KeyBindingErrorCode = 'empty' | 'invalid' | 'reserved' | 'duplicate' | 'unknown-action'

export interface KeyBindingError {
  actionId: string
  chord: string
  code: KeyBindingErrorCode
}

export interface KeyBindingValidationResult {
  valid: boolean
  conflicts: KeyBindingConflict[]
  errors: KeyBindingError[]
  normalized: KeyBindingMap
}

const modifierNames = new Map([
  ['ctrl', 'Ctrl'],
  ['control', 'Ctrl'],
  ['alt', 'Alt'],
  ['shift', 'Shift'],
  ['meta', 'Meta'],
  ['cmd', 'Meta'],
  ['command', 'Meta'],
])
const modifierOrder = ['Ctrl', 'Alt', 'Shift', 'Meta']
const namedKeys = new Map([
  ['esc', 'Escape'],
  ['escape', 'Escape'],
  ['enter', 'Enter'],
  ['return', 'Enter'],
  ['space', 'Space'],
  ['spacebar', 'Space'],
  ['tab', 'Tab'],
  ['backspace', 'Backspace'],
  ['delete', 'Delete'],
  ['home', 'Home'],
  ['end', 'End'],
  ['pageup', 'PageUp'],
  ['pagedown', 'PageDown'],
  ['arrowup', 'ArrowUp'],
  ['arrowdown', 'ArrowDown'],
  ['arrowleft', 'ArrowLeft'],
  ['arrowright', 'ArrowRight'],
])
const reservedChords = new Set(['Escape', 'Alt+F4', 'Ctrl+W', 'Meta+W'])

function normalizeMainKey(value: string) {
  const trimmed = value.trim()
  if (!trimmed) return ''
  const lower = trimmed.toLocaleLowerCase()
  const named = namedKeys.get(lower)
  if (named) return named
  if (/^f(?:[1-9]|1[0-9]|2[0-4])$/i.test(trimmed)) return trimmed.toUpperCase()
  if (trimmed.length === 1) return trimmed.toLocaleUpperCase()
  return ''
}

export function normalizeKeyChord(value: string) {
  const trimmed = value.trim()
  if (!trimmed) return ''
  const segments = trimmed.split('+').map((segment) => segment.trim())
  if (segments.some((segment) => !segment)) return ''

  const modifiers = new Set<string>()
  const mainKeys: string[] = []
  for (const segment of segments) {
    const modifier = modifierNames.get(segment.toLocaleLowerCase())
    if (modifier) modifiers.add(modifier)
    else mainKeys.push(segment)
  }
  if (mainKeys.length !== 1) return ''
  const key = normalizeMainKey(mainKeys[0]!)
  if (!key) return ''

  return [
    ...modifierOrder.filter((modifier) => modifiers.has(modifier)),
    key,
  ].join('+')
}

export function keyChordFromEvent(event: KeyboardEvent) {
  const key = normalizeMainKey(event.key === ' ' ? 'Space' : event.key)
  if (!key || ['Control', 'Alt', 'Shift', 'Meta'].includes(event.key)) return null
  return [
    ...(event.ctrlKey ? ['Ctrl'] : []),
    ...(event.altKey ? ['Alt'] : []),
    ...(event.shiftKey ? ['Shift'] : []),
    ...(event.metaKey ? ['Meta'] : []),
    key,
  ].join('+')
}

export function validateKeyBindings(
  bindings: Record<string, readonly string[] | undefined>,
): KeyBindingValidationResult {
  const errors: KeyBindingError[] = []
  const normalized: KeyBindingMap = {}
  const entriesByChord = new Map<string, ActionId[]>()

  for (const [rawActionId, chords] of Object.entries(bindings)) {
    if (!isActionId(rawActionId)) {
      errors.push({ actionId: rawActionId, chord: '', code: 'unknown-action' })
      continue
    }
    if (!chords?.length) {
      errors.push({ actionId: rawActionId, chord: '', code: 'empty' })
      continue
    }

    const actionId = rawActionId
    const actionChords: string[] = []
    const seen = new Set<string>()
    for (const rawChord of chords) {
      const chord = normalizeKeyChord(rawChord)
      if (!rawChord.trim()) {
        errors.push({ actionId, chord: rawChord, code: 'empty' })
        continue
      }
      if (!chord) {
        errors.push({ actionId, chord: rawChord, code: 'invalid' })
        continue
      }
      if (reservedChords.has(chord)) {
        errors.push({ actionId, chord, code: 'reserved' })
        continue
      }
      if (seen.has(chord)) {
        errors.push({ actionId, chord, code: 'duplicate' })
        continue
      }

      seen.add(chord)
      actionChords.push(chord)
      entriesByChord.set(chord, [...(entriesByChord.get(chord) ?? []), actionId])
    }
    normalized[actionId] = actionChords
  }

  const conflicts: KeyBindingConflict[] = []
  for (const [chord, actionIds] of entriesByChord) {
    for (let firstIndex = 0; firstIndex < actionIds.length; firstIndex += 1) {
      for (let secondIndex = firstIndex + 1; secondIndex < actionIds.length; secondIndex += 1) {
        const firstId = actionIds[firstIndex]!
        const secondId = actionIds[secondIndex]!
        const first = getActionDefinition(firstId)
        const second = getActionDefinition(secondId)
        if (!contextsOverlap(first.context, second.context)) continue
        conflicts.push({
          chord,
          actionIds: [firstId, secondId],
          actionNames: [first.name, second.name],
        })
      }
    }
  }

  return {
    valid: errors.length === 0 && conflicts.length === 0,
    conflicts,
    errors,
    normalized,
  }
}
