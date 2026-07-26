<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { Keyboard, X } from 'lucide-vue-next'
import {
  keyChordFromEvent,
  normalizeKeyChord,
  validateKeyBindings,
} from './keybindingValidation'

const props = defineProps<{
  open: boolean
  actionName: string
}>()

const emit = defineEmits<{
  record: [chord: string]
  cancel: []
}>()

const captured = ref(false)
const error = ref('')
const dialog = ref<HTMLElement | null>(null)
let restoreTarget: HTMLElement | null = null

function cancel() {
  if (captured.value) return
  captured.value = true
  emit('cancel')
}

function handleKeydown(event: KeyboardEvent) {
  if (!props.open || captured.value || event.isComposing || event.keyCode === 229) return
  if (event.key === 'Escape') {
    event.preventDefault()
    cancel()
    return
  }

  // 不把裸 Tab 录成快捷键：它是唯一的焦点导航手段，录制它会让
  // 取消按钮永远无法用键盘到达（Tab 绑定在应用里也必然与焦点导航冲突）。
  if (event.key === 'Tab' && !event.ctrlKey && !event.altKey && !event.metaKey) return

  // Enter/Space 落在对话框内的按钮上时，让按钮正常触发（例如“取消”），
  // 而不是被当作待录制的键吞掉。想录制 Enter 本身，把焦点留在对话框上即可。
  if (
    (event.key === 'Enter' || event.key === ' ')
    && event.target instanceof HTMLElement
    && dialog.value?.contains(event.target)
    && event.target.closest('button')
  ) return

  const chord = normalizeKeyChord(keyChordFromEvent(event) ?? '')
  if (!chord) return
  event.preventDefault()
  event.stopPropagation()

  const validation = validateKeyBindings({ 'quiz.next': [chord] })
  if (validation.errors.some(({ code }) => code === 'reserved')) {
    error.value = `${chord} 为系统保留组合键，请换一个组合键`
    return
  }

  captured.value = true
  emit('record', chord)
}

function containFocus(event: FocusEvent) {
  if (!props.open || !dialog.value) return
  const target = event.target
  if (target instanceof Node && !dialog.value.contains(target)) dialog.value.focus()
}

watch(() => props.open, (open) => {
  if (open) {
    captured.value = false
    error.value = ''
    restoreTarget = document.activeElement instanceof HTMLElement
      ? document.activeElement
      : null
    void nextTick(() => dialog.value?.focus())
    return
  }

  const target = restoreTarget
  restoreTarget = null
  if (target?.isConnected) void nextTick(() => target.focus())
}, { immediate: true })

onMounted(() => {
  window.addEventListener('keydown', handleKeydown, true)
  document.addEventListener('focusin', containFocus)
})
onBeforeUnmount(() => {
  window.removeEventListener('keydown', handleKeydown, true)
  document.removeEventListener('focusin', containFocus)
})
</script>

<template>
  <div v-if="open" class="recorder-backdrop" @click.self="cancel">
    <section
      ref="dialog"
      class="shortcut-recorder"
      role="dialog"
      aria-modal="true"
      aria-labelledby="shortcut-recorder-title"
      tabindex="-1"
    >
      <header>
        <div>
          <span class="page-kicker">{{ actionName }}</span>
          <h2 id="shortcut-recorder-title">录制快捷键</h2>
        </div>
        <button class="icon-button" type="button" aria-label="取消录制" @click="cancel">
          <X :size="17" aria-hidden="true" />
        </button>
      </header>

      <div class="recorder-state" aria-live="polite">
        <Keyboard :size="26" aria-hidden="true" />
        <strong>等待按键</strong>
        <span class="recorder-hint">按 Esc 取消录制</span>
      </div>
      <p v-if="error" class="recorder-error" role="alert">{{ error }}</p>
      <button class="recorder-cancel" type="button" @click="cancel">取消</button>
    </section>
  </div>
</template>

<style scoped>
.recorder-backdrop {
  position: fixed;
  inset: 0;
  z-index: 60;
  display: grid;
  place-items: center;
  padding: 20px;
  background: rgb(20 30 25 / 0.34);
}

.shortcut-recorder {
  width: min(420px, 100%);
  padding: 20px;
  border: 1px solid var(--line);
  border-radius: 7px;
  color: var(--ink);
  background: var(--surface);
  box-shadow: 0 24px 64px rgb(20 30 25 / 0.22);
}

.shortcut-recorder > header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 18px;
}

.shortcut-recorder h2 {
  margin: 5px 0 0;
  font-family: Georgia, "Songti SC", serif;
  font-size: 21px;
  font-weight: 600;
}

.recorder-state {
  min-height: 104px;
  margin-top: 20px;
  display: grid;
  place-content: center;
  justify-items: center;
  gap: 9px;
  border: 1px dashed var(--line-strong);
  border-radius: 6px;
  color: var(--green-deep);
  background: var(--green-soft);
}

.recorder-state strong { font-size: 13px; }

.recorder-error {
  margin: 12px 0 0;
  padding: 9px 10px;
  color: var(--coral);
  border: 1px solid #e9c3bd;
  border-radius: 5px;
  background: var(--coral-soft);
  font-size: 12px;
}

.recorder-cancel {
  min-height: 34px;
  margin-top: 16px;
  padding: 0 12px;
  float: right;
  border: 1px solid var(--line);
  border-radius: 5px;
  color: var(--muted);
  background: var(--surface);
}
</style>
