<script lang="ts">
export function clampStatsRatio(value: number) {
  return Math.min(0.34, Math.max(0.17, value))
}

export function splitGridTemplate(value: number) {
  const statsFactor = clampStatsRatio(value) * 100
  return `minmax(0, ${100 - statsFactor}fr) 12px minmax(240px, ${statsFactor}fr)`
}
</script>

<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { X } from 'lucide-vue-next'

const props = defineProps<{ ratio: number; visible: boolean }>()
const emit = defineEmits<{
  'update:ratio': [ratio: number]
  'update:visible': [visible: boolean]
}>()

const container = ref<HTMLElement | null>(null)
const narrow = ref(false)
const overlay = ref<HTMLElement | null>(null)
const overlayOpen = computed(() => props.visible && narrow.value)
let lastFocused: HTMLElement | null = null
const dragging = ref(false)
const safeRatio = computed(() => clampStatsRatio(props.ratio))
const gridStyle = computed(() => ({
  gridTemplateColumns: splitGridTemplate(safeRatio.value),
}))
let mediaQuery: MediaQueryList | undefined

function updateFromPointer(clientX: number) {
  const bounds = container.value?.getBoundingClientRect()
  if (!bounds?.width) return
  const next = clampStatsRatio((bounds.right - clientX) / bounds.width)
  // 拖动越界时指针还在动、clamp 后的值却没变——别为相同值发事件，
  // 每次 emit 都会整体替换偏好对象并触发 QuizView 重渲染。
  if (next === clampStatsRatio(props.ratio)) return
  emit('update:ratio', next)
}

function startDrag(event: PointerEvent) {
  dragging.value = true
  ;(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId)
  updateFromPointer(event.clientX)
}

function moveDrag(event: PointerEvent) {
  if (dragging.value) updateFromPointer(event.clientX)
}

function endDrag(event: PointerEvent) {
  dragging.value = false
  const target = event.currentTarget as HTMLElement
  if (target.hasPointerCapture(event.pointerId)) target.releasePointerCapture(event.pointerId)
}

function handleSeparatorKey(event: KeyboardEvent) {
  let nextRatio: number | undefined
  if (event.key === 'ArrowLeft') nextRatio = safeRatio.value + 0.01
  if (event.key === 'ArrowRight') nextRatio = safeRatio.value - 0.01
  if (event.key === 'Home') nextRatio = 0.17
  if (event.key === 'End') nextRatio = 0.34
  if (nextRatio === undefined) return
  event.preventDefault()
  emit('update:ratio', clampStatsRatio(nextRatio))
}

function resetRatio() {
  emit('update:ratio', 0.22)
}

function trapFocus(event: KeyboardEvent) {
  if (event.key === 'Escape') {
    event.preventDefault()
    emit('update:visible', false)
    return
  }
  if (event.key !== 'Tab' || !overlay.value) return
  const focusable = overlay.value.querySelectorAll<HTMLElement>(
    'button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])',
  )
  if (!focusable.length) return
  const first = focusable[0]!
  const last = focusable[focusable.length - 1]!
  if (event.shiftKey) {
    if (document.activeElement === first) { event.preventDefault(); last.focus() }
  } else {
    if (document.activeElement === last) { event.preventDefault(); first.focus() }
  }
}

function closeOverlay() {
  emit('update:visible', false)
}

watch(overlayOpen, async (open) => {
  if (open) {
    lastFocused = document.activeElement as HTMLElement | null
    await nextTick()
    const focusable = overlay.value?.querySelector<HTMLElement>(
      'button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])',
    )
    if (focusable) focusable.focus()
    else overlay.value?.focus()
  } else if (lastFocused) {
    lastFocused.focus()
    lastFocused = null
  }
})

function syncNarrow(event: MediaQueryList | MediaQueryListEvent) {
  narrow.value = event.matches
}

onMounted(() => {
  mediaQuery = window.matchMedia('(max-width: 1099px)')
  syncNarrow(mediaQuery)
  mediaQuery.addEventListener('change', syncNarrow)
})

onBeforeUnmount(() => mediaQuery?.removeEventListener('change', syncNarrow))

// 父组件（QuizView）需要知道统计浮层是否处于模态状态：
// 键盘调度器要在浮层打开时进入 overlay 上下文，避免快捷键穿透作答。
defineExpose({ overlayOpen })
</script>

<template>
  <div
    ref="container"
    class="resizable-split"
    :class="{ 'stats-hidden': !visible || narrow, dragging }"
    :style="visible && !narrow ? gridStyle : undefined"
  >
    <section class="split-primary">
      <slot name="primary" />
    </section>

    <div
      v-if="visible && !narrow"
      class="split-separator"
      role="separator"
      aria-label="调整题目与统计区域比例"
      aria-orientation="vertical"
      aria-valuemin="17"
      aria-valuemax="34"
      :aria-valuenow="Math.round(safeRatio * 100)"
      tabindex="0"
      @dblclick="resetRatio"
      @keydown="handleSeparatorKey"
      @pointerdown="startDrag"
      @pointermove="moveDrag"
      @pointerup="endDrag"
      @pointercancel="endDrag"
    >
      <span aria-hidden="true"></span>
    </div>

    <aside v-if="visible && !narrow" class="split-stats" aria-label="学习脉搏">
      <slot name="stats" />
    </aside>

    <Teleport to="body">
      <div
        v-if="overlayOpen"
        ref="overlay"
        class="stats-overlay-backdrop"
        role="dialog"
        aria-modal="true"
        aria-label="学习脉搏"
        tabindex="-1"
        @keydown="trapFocus"
        @click.self="closeOverlay"
      >
        <aside class="stats-overlay">
          <header>
            <strong>学习脉搏</strong>
            <button class="icon-button" type="button" title="关闭统计" @click="closeOverlay">
              <X :size="17" aria-hidden="true" />
            </button>
          </header>
          <slot name="stats" />
        </aside>
      </div>
    </Teleport>
  </div>
</template>
