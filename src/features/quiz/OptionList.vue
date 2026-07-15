<script setup lang="ts">
import { computed } from 'vue'
import { Check, X } from 'lucide-vue-next'
import type { Question } from '../../types/app'
import { resolveOptionOrder } from './optionPresentation'

const props = defineProps<{
  options: Question['options']
  optionOrder: string[]
  optionLabels: string[]
  selectedKeys: string[]
  correctAnswer: string
  questionType: 'single_choice' | 'multiple_choice' | 'true_false' | 'fill_blank'
  revealed: boolean
  disabled?: boolean
}>()

const emit = defineEmits<{ select: [canonicalKey: string] }>()
const optionByKey = computed(() => new Map(props.options.map((option) => [option.key, option])))
const displayedOptions = computed(() => resolveOptionOrder(
  props.options.map(({ key }) => key),
  props.optionOrder,
).map((key, displayIndex) => ({
  key,
  displayIndex,
  label: props.optionLabels[displayIndex] ?? String(displayIndex + 1),
  option: optionByKey.value.get(key)!,
})))
const correctKeys = computed(() => {
  if (props.questionType === 'true_false') {
    const expected = props.correctAnswer.trim().toLocaleLowerCase()
    const matching = props.options.find(({ content }) => {
      const value = cleanOption(content).toLocaleLowerCase()
      return value === expected
        || (['对', '正确', 'true'].includes(expected) && ['对', '正确', 'true'].includes(value))
        || (['错', '错误', 'false'].includes(expected) && ['错', '错误', 'false'].includes(value))
    })
    return new Set(matching ? [matching.key] : [])
  }
  return new Set(props.correctAnswer.toUpperCase().match(/[A-Z]/g) ?? [])
})

function cleanOption(content: string) {
  return content.replace(/^\s*[A-Z]\s*[.．、]\s*/i, '')
}
</script>

<template>
  <div class="focus-option-list">
    <button
      v-for="item in displayedOptions"
      :key="item.key"
      type="button"
      :class="{
        selected: selectedKeys.includes(item.key),
        correct: revealed && correctKeys.has(item.key),
        wrong: revealed && selectedKeys.includes(item.key) && !correctKeys.has(item.key),
      }"
      :aria-pressed="selectedKeys.includes(item.key)"
      :disabled="disabled || revealed"
      @click="emit('select', item.key)"
    >
      <kbd>{{ item.label }}</kbd>
      <span>{{ cleanOption(item.option.content) }}</span>
      <Check v-if="revealed && correctKeys.has(item.key)" :size="17" aria-hidden="true" />
      <X v-else-if="revealed && selectedKeys.includes(item.key)" :size="17" aria-hidden="true" />
    </button>
  </div>
</template>
