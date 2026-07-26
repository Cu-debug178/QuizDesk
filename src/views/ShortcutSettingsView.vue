<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import {
  CheckCircle2,
  Plus,
  RotateCcw,
  Save,
  Trash2,
} from 'lucide-vue-next'
import ShortcutRecorder from '../features/shortcuts/ShortcutRecorder.vue'
import {
  actionDefinitions,
  defaultKeyBindings,
} from '../features/shortcuts/actionRegistry'
import type {
  ActionDefinition,
  ActionGroup,
  ActionId,
} from '../features/shortcuts/actionRegistry'
import { validateKeyBindings } from '../features/shortcuts/keybindingValidation'
import { usePreferencesStore } from '../stores/preferences'
import { profilePreferencesSchema } from '../types/app'
import type { ProfilePreferences } from '../types/app'

type CompleteKeyBindings = Record<ActionId, string[]>
type SaveState = 'idle' | 'saved'

const preferences = usePreferencesStore()
const letterLabels = ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I']
const numberLabels = ['1', '2', '3', '4', '5', '6', '7', '8', '9']
const groupOrder: ActionGroup[] = ['answer', 'navigation', 'grading', 'progress', 'application']
const groupNames: Record<ActionGroup, string> = {
  answer: '作答',
  navigation: '导航',
  grading: '判题',
  progress: '学习进度',
  application: '应用',
}

const optionLabels = ref<string[]>([...letterLabels])
const shuffleOptions = ref(false)
const keyBindings = ref<CompleteKeyBindings>(createDefaultBindings())
const baseline = ref('')
const recorderAction = ref<ActionDefinition | null>(null)
const saveState = ref<SaveState>('idle')

const actionGroups = computed(() => groupOrder.map((group) => ({
  id: group,
  name: groupNames[group],
  actions: actionDefinitions.filter((definition) => definition.group === group),
})))
const bindingValidation = computed(() => validateKeyBindings(keyBindings.value))
const labelError = computed(() => {
  const normalized = optionLabels.value.map((label) => label.trim())
  if (normalized.some((label) => !label)) return '九个选项位置都需要标记'
  if (normalized.some((label) => [...label].length > 4)) return '每个选项标记最多 4 个字符'
  if (new Set(normalized.map((label) => label.toLocaleLowerCase())).size !== normalized.length) {
    return '选项标记忽略大小写后不能重复'
  }
  return ''
})
const editorSnapshot = computed(() => JSON.stringify({
  optionLabels: optionLabels.value,
  shuffleOptions: shuffleOptions.value,
  keyBindings: keyBindings.value,
}))
const dirty = computed(() => editorSnapshot.value !== baseline.value)
const normalizedEffectiveBindings = computed<CompleteKeyBindings>(() => Object.fromEntries(
  actionDefinitions.map(({ id }) => [
    id,
    [...(bindingValidation.value.normalized[id] ?? keyBindings.value[id])],
  ]),
) as CompleteKeyBindings)
const candidate = computed<ProfilePreferences>(() => ({
  ...preferences.draft,
  optionLabels: optionLabels.value.map((label) => label.trim()),
  shuffleOptions: shuffleOptions.value,
  keyBindings: bindingOverrides(normalizedEffectiveBindings.value),
}))
const schemaValid = computed(() => profilePreferencesSchema.safeParse(candidate.value).success)
const canSave = computed(() => (
  dirty.value
  && !preferences.saving
  && !labelError.value
  && bindingValidation.value.valid
  && schemaValid.value
))

function createDefaultBindings(): CompleteKeyBindings {
  return Object.fromEntries(actionDefinitions.map(({ id }) => [id, [...defaultKeyBindings[id]]])) as CompleteKeyBindings
}

function bindingOverrides(bindings: CompleteKeyBindings): ProfilePreferences['keyBindings'] {
  return Object.fromEntries(actionDefinitions.flatMap(({ id }) => {
    const chords = bindings[id]
    const defaults = defaultKeyBindings[id]
    const unchanged = chords.length === defaults.length
      && chords.every((chord, index) => chord === defaults[index])
    return unchanged ? [] : [[id, [...chords]]]
  }))
}

function effectiveBindings(source: ProfilePreferences): CompleteKeyBindings {
  return Object.fromEntries(actionDefinitions.map(({ id }) => {
    const hasOverride = Object.prototype.hasOwnProperty.call(source.keyBindings, id)
    return [id, [...(hasOverride ? source.keyBindings[id] ?? [] : defaultKeyBindings[id])]]
  })) as CompleteKeyBindings
}

function resetFromStore() {
  optionLabels.value = [...preferences.draft.optionLabels]
  shuffleOptions.value = preferences.draft.shuffleOptions
  keyBindings.value = effectiveBindings(preferences.draft)
  baseline.value = editorSnapshot.value
  recorderAction.value = null
  saveState.value = 'idle'
}

function markEdited() {
  saveState.value = 'idle'
}

function applyLabelPreset(labels: string[]) {
  optionLabels.value = [...labels]
  markEdited()
}

function openRecorder(action: ActionDefinition) {
  recorderAction.value = action
}

function recordChord(chord: string) {
  const action = recorderAction.value
  if (!action) return
  keyBindings.value = {
    ...keyBindings.value,
    [action.id]: [...keyBindings.value[action.id], chord],
  }
  recorderAction.value = null
  markEdited()
}

function removeChord(actionId: ActionId, index: number) {
  keyBindings.value = {
    ...keyBindings.value,
    [actionId]: keyBindings.value[actionId].filter((_, bindingIndex) => bindingIndex !== index),
  }
  markEdited()
}

function actionErrors(actionId: ActionId) {
  return bindingValidation.value.errors
    .filter((error) => error.actionId === actionId)
    .map((error) => {
      if (error.code === 'empty') return error.chord ? '快捷键不能为空' : '至少保留一个快捷键'
      if (error.code === 'reserved') return `${error.chord} 是系统保留组合键`
      if (error.code === 'duplicate') return `${error.chord} 重复`
      if (error.code === 'invalid') return `${error.chord || '该输入'} 不是有效快捷键`
      return '快捷键配置无效'
    })
}

function restoreDefaults() {
  if (!window.confirm('恢复默认选项标记、选项顺序与快捷键吗？')) return
  optionLabels.value = [...letterLabels]
  shuffleOptions.value = false
  keyBindings.value = createDefaultBindings()
  markEdited()
}

async function save() {
  if (!canSave.value) return
  saveState.value = 'idle'
  preferences.replaceDraft(candidate.value)
  try {
    await preferences.save()
    resetFromStore()
    saveState.value = 'saved'
  } catch {
    // The store keeps the parsed service error and leaves persisted state unchanged.
  }
}

watch(() => preferences.profileId, resetFromStore, { immediate: true })
</script>

<template>
  <section class="page-container shortcut-settings-page">
    <header class="settings-heading">
      <div>
        <span class="page-kicker">当前档案</span>
        <h1>快捷键与选项</h1>
      </div>
      <div class="settings-heading-actions">
        <button type="button" :disabled="preferences.saving" @click="restoreDefaults">
          <RotateCcw :size="16" aria-hidden="true" />恢复默认
        </button>
        <button class="primary-action" type="button" :disabled="!canSave" @click="save">
          <Save :size="16" aria-hidden="true" />
          {{ preferences.saving ? '保存中' : '保存设置' }}
        </button>
      </div>
    </header>

    <p class="settings-save-state" role="status" aria-live="polite">
      <template v-if="saveState === 'saved'"><CheckCircle2 :size="15" aria-hidden="true" />设置已保存</template>
    </p>
    <p v-if="preferences.error" class="settings-error" role="alert">{{ preferences.error }}</p>

    <fieldset class="settings-form" :disabled="preferences.saving">
      <legend class="sr-only">快捷键与选项设置</legend>

      <section class="settings-section" aria-labelledby="option-labels-title">
        <header>
          <span class="settings-section-index">01</span>
          <div>
            <h2 id="option-labels-title">选项标记</h2>
            <p>按显示位置设置九个短标记</p>
          </div>
        </header>
        <div class="settings-section-content">
          <div class="label-presets" role="group" aria-label="选项标记预设">
            <button type="button" :aria-pressed="optionLabels.join('') === letterLabels.join('')" @click="applyLabelPreset(letterLabels)">A-I</button>
            <button type="button" :aria-pressed="optionLabels.join('') === numberLabels.join('')" @click="applyLabelPreset(numberLabels)">1-9</button>
          </div>
          <div class="option-label-grid">
            <label v-for="(_, index) in optionLabels" :key="index">
              <span>位置 {{ index + 1 }}</span>
              <input
                v-model="optionLabels[index]"
                type="text"
                maxlength="4"
                :aria-label="`位置 ${index + 1} 标记`"
                :aria-invalid="Boolean(labelError)"
                @input="markEdited"
              />
            </label>
          </div>
          <p v-if="labelError" class="field-error" role="alert">{{ labelError }}</p>
        </div>
      </section>

      <section class="settings-section" aria-labelledby="option-order-title">
        <header>
          <span class="settings-section-index">02</span>
          <div>
            <h2 id="option-order-title">选项顺序</h2>
            <p>新建场次的档案默认值</p>
          </div>
        </header>
        <div class="settings-section-content">
          <label class="shuffle-toggle">
            <input v-model="shuffleOptions" type="checkbox" @change="markEdited" />
            <span class="toggle-track" aria-hidden="true"><i></i></span>
            <span>
              <strong>默认随机选项顺序</strong>
              <small>只调整显示位置；选择会映射回题目的原始选项标识后再判题。</small>
            </span>
          </label>
        </div>
      </section>

      <section class="settings-section shortcut-section" aria-labelledby="shortcuts-title">
        <header>
          <span class="settings-section-index">03</span>
          <div>
            <h2 id="shortcuts-title">快捷键</h2>
            <p>同一操作可保留多个组合键</p>
          </div>
        </header>
        <div class="settings-section-content">
          <div v-if="bindingValidation.conflicts.length" class="binding-conflicts" role="alert">
            <strong>存在快捷键冲突</strong>
            <ul>
              <li v-for="conflict in bindingValidation.conflicts" :key="`${conflict.chord}-${conflict.actionIds.join('-')}`">
                <kbd>{{ conflict.chord }}</kbd>
                <span>{{ conflict.actionNames[0] }} 与 {{ conflict.actionNames[1] }}</span>
              </li>
            </ul>
          </div>

          <section v-for="group in actionGroups" :key="group.id" class="shortcut-group" :aria-labelledby="`shortcut-group-${group.id}`">
            <h3 :id="`shortcut-group-${group.id}`">{{ group.name }}</h3>
            <div
              v-for="action in group.actions"
              :key="action.id"
              class="shortcut-row"
              role="group"
              :aria-label="action.name"
            >
              <div class="shortcut-action-name">{{ action.name }}</div>
              <div class="shortcut-bindings">
                <span v-for="(chord, index) in keyBindings[action.id]" :key="`${chord}-${index}`" class="binding-chip">
                  <kbd>{{ chord }}</kbd>
                  <button type="button" :aria-label="`删除 ${action.name} 快捷键 ${chord}`" title="删除快捷键" @click="removeChord(action.id, index)">
                    <Trash2 :size="13" aria-hidden="true" />
                  </button>
                </span>
                <button class="add-binding" type="button" aria-label="添加快捷键" @click="openRecorder(action)">
                  <Plus :size="14" aria-hidden="true" /><span>添加快捷键</span>
                </button>
              </div>
              <p v-for="message in actionErrors(action.id)" :key="message" class="binding-error" role="alert">{{ message }}</p>
            </div>
          </section>
        </div>
      </section>
    </fieldset>

    <ShortcutRecorder
      :open="Boolean(recorderAction)"
      :action-name="recorderAction?.name ?? ''"
      @cancel="recorderAction = null"
      @record="recordChord"
    />
  </section>
</template>

<style scoped>
.shortcut-settings-page { width: min(1120px, calc(100% - 48px)); padding-top: 44px; }

.settings-heading {
  display: flex;
  align-items: end;
  justify-content: space-between;
  gap: 24px;
  padding-bottom: 25px;
}

.settings-heading h1 {
  margin: 8px 0 0;
  font-family: Georgia, "Songti SC", serif;
  font-size: 34px;
  font-weight: 600;
}

.settings-heading-actions { display: flex; gap: 8px; }
.settings-heading-actions > button {
  min-height: 36px;
  padding: 0 12px;
  display: inline-flex;
  align-items: center;
  gap: 7px;
  border: 1px solid var(--line);
  border-radius: 5px;
  color: var(--muted);
  background: var(--surface);
}
.settings-heading-actions > .primary-action { color: #fff; border-color: var(--green-deep); background: var(--green); }

.settings-save-state {
  min-height: 24px;
  margin: -12px 0 0;
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 5px;
  color: var(--green-deep);
  font-size: 12px;
}

.settings-error, .field-error, .binding-error { color: var(--coral); font-size: 12px; }
.settings-error { padding: 10px 12px; border: 1px solid #e9c3bd; background: var(--coral-soft); }
.settings-form { min-width: 0; margin: 0; padding: 0; border: 0; }
.settings-section {
  padding: 30px 0 34px;
  display: grid;
  grid-template-columns: 230px minmax(0, 1fr);
  gap: 40px;
  border-top: 1px solid var(--line);
}
.settings-section > header { display: grid; grid-template-columns: 29px 1fr; align-items: start; gap: 10px; }
.settings-section-index { color: var(--green); font: 11px/1.7 ui-monospace, Consolas, monospace; }
.settings-section h2 { margin: 0; font-family: Georgia, "Songti SC", serif; font-size: 21px; font-weight: 600; }
.settings-section header p { margin: 6px 0 0; color: var(--muted); font-size: 11px; line-height: 1.5; }
.settings-section-content { min-width: 0; }

.label-presets { display: inline-grid; grid-template-columns: 1fr 1fr; gap: 3px; padding: 3px; border: 1px solid var(--line); border-radius: 6px; background: var(--canvas); }
.label-presets button { min-width: 72px; min-height: 30px; border: 0; border-radius: 4px; color: var(--muted); background: transparent; font-size: 12px; }
.label-presets button[aria-pressed="true"] { color: var(--green-deep); background: var(--surface); box-shadow: 0 1px 4px rgb(20 30 25 / 0.1); }
.option-label-grid { margin-top: 16px; display: grid; grid-template-columns: repeat(9, minmax(54px, 1fr)); gap: 7px; }
.option-label-grid label { min-width: 0; display: grid; gap: 5px; }
.option-label-grid span { color: var(--muted); font-size: 10px; text-align: center; }
.option-label-grid input { width: 100%; height: 38px; padding: 0 6px; border: 1px solid var(--line); border-radius: 5px; outline: 0; color: var(--ink); background: var(--surface); text-align: center; font-weight: 650; }
.option-label-grid input:focus { border-color: var(--green); }
.field-error { margin: 9px 0 0; }

.shuffle-toggle { position: relative; min-height: 64px; display: grid; grid-template-columns: 36px minmax(0, 1fr); align-items: center; gap: 12px; cursor: pointer; }
.shuffle-toggle input { position: absolute; z-index: 1; left: 0; top: 50%; width: 36px; height: 20px; margin: 0; opacity: 0; cursor: pointer; transform: translateY(-50%); }
.toggle-track { position: relative; width: 36px; height: 20px; border-radius: 10px; background: #b7c0ba; transition: background .15s ease; }
.toggle-track i { position: absolute; top: 3px; left: 3px; width: 14px; height: 14px; border-radius: 50%; background: #fff; transition: transform .15s ease; }
.shuffle-toggle input:checked + .toggle-track { background: var(--green); }
.shuffle-toggle input:checked + .toggle-track i { transform: translateX(16px); }
.shuffle-toggle input:focus-visible + .toggle-track { outline: 2px solid #4b9a73; outline-offset: 3px; }
.shuffle-toggle strong, .shuffle-toggle small { display: block; }
.shuffle-toggle strong { font-size: 13px; }
.shuffle-toggle small { margin-top: 5px; color: var(--muted); font-size: 11px; line-height: 1.55; }

.binding-conflicts { margin-bottom: 22px; padding: 11px 13px; border: 1px solid #e4c39d; border-radius: 5px; color: #7b541a; background: var(--amber-soft); font-size: 12px; }
.binding-conflicts ul { margin: 9px 0 0; padding: 0; display: grid; gap: 7px; list-style: none; }
.binding-conflicts li { display: flex; align-items: center; gap: 9px; }
.shortcut-group + .shortcut-group { margin-top: 25px; }
.shortcut-group h3 { margin: 0 0 7px; color: var(--muted); font-size: 11px; font-weight: 650; }
.shortcut-row { min-height: 54px; padding: 9px 0; display: grid; grid-template-columns: minmax(145px, .72fr) minmax(0, 1.7fr); align-items: center; gap: 14px; border-top: 1px solid var(--line); }
.shortcut-action-name { font-size: 12px; font-weight: 600; }
.shortcut-bindings { min-width: 0; display: flex; align-items: center; flex-wrap: wrap; gap: 6px; }
.binding-chip { height: 30px; display: inline-flex; align-items: center; border: 1px solid var(--line); border-radius: 5px; background: var(--surface); }
.binding-chip kbd { border: 0; border-radius: 4px 0 0 4px; }
.binding-chip button { width: 27px; height: 100%; padding: 0; display: grid; place-items: center; border: 0; border-left: 1px solid var(--line); color: var(--soft-muted); background: transparent; }
.binding-chip button:hover { color: var(--coral); background: var(--coral-soft); }
.add-binding { min-height: 30px; padding: 0 9px; display: inline-flex; align-items: center; gap: 5px; border: 1px dashed var(--line-strong); border-radius: 5px; color: var(--muted); background: transparent; font-size: 11px; }
.add-binding:hover { color: var(--green-deep); border-color: var(--green); background: var(--green-soft); }
.binding-error { grid-column: 2; margin: -3px 0 2px; }

@media (max-width: 850px) {
  .settings-section { grid-template-columns: 1fr; gap: 20px; }
  .option-label-grid { grid-template-columns: repeat(3, 1fr); }
}

@media (max-width: 620px) {
  .shortcut-settings-page { width: min(100% - 32px, 560px); padding-top: 34px; }
  .settings-heading { align-items: start; }
  .settings-heading h1 { font-size: 28px; }
  .settings-heading-actions { flex-direction: column-reverse; align-items: stretch; }
  .settings-heading-actions > button { justify-content: center; }
  .shortcut-row { grid-template-columns: 1fr; gap: 7px; }
  .binding-error { grid-column: 1; }
  .add-binding span { display: none; }
}
</style>
