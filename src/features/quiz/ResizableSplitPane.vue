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
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { X } from 'lucide-vue-next'

const props = defineProps<{ ratio: number; visible: boolean }>()
const emit = defineEmits<{
  'update:ratio': [ratio: number]
  'update:visible': [visible: boolean]
}>()

const container = ref<HTMLElement | null>(null)
const narrow = ref(false)
const dragging = ref(false)
const safeRatio = computed(() => clampStatsRatio(props.ratio))
const gridStyle = computed(() => ({
  gridTemplateColumns: splitGridTemplate(safeRatio.value),
}))
let mediaQuery: MediaQueryList | undefined

function updateFromPointer(clientX: number) {
  const bounds = container.value?.getBoundingClientRect()
  if (!bounds?.width) return
  emit('update:ratio', clampStatsRatio((bounds.right - clientX) / bounds.width))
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

function syncNarrow(event: MediaQueryList | MediaQueryListEvent) {
  narrow.value = event.matches
}

onMounted(() => {
  mediaQuery = window.matchMedia('(max-width: 1099px)')
  syncNarrow(mediaQuery)
  mediaQuery.addEventListener('change', syncNarrow)
})

onBeforeUnmount(() => mediaQuery?.removeEventListener('change', syncNarrow))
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
      <div v-if="visible && narrow" class="stats-overlay-backdrop" @click.self="emit('update:visible', false)">
        <aside class="stats-overlay" aria-label="学习脉搏">
          <header>
            <strong>学习脉搏</strong>
            <button class="icon-button" type="button" title="关闭统计" @click="emit('update:visible', false)">
              <X :size="17" aria-hidden="true" />
            </button>
          </header>
          <slot name="stats" />
        </aside>
      </div>
    </Teleport>
  </div>
</template>
