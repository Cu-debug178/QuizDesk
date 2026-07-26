<script setup lang="ts">
import { computed } from 'vue'
import { ArrowRight } from 'lucide-vue-next'
import type { SubjectOverview } from '../../stores/workspace'

const props = defineProps<{ subject: SubjectOverview }>()
const emit = defineEmits<{ open: [subjectId: string] }>()
const total = computed(() => props.subject.typeBreakdown.reduce((sum, item) => sum + item.count, 0))
const accessibleName = computed(() => [
  props.subject.name,
  `${props.subject.questionCount} 道题`,
  `${props.subject.sourceCount} 份来源`,
  `${props.subject.bankCount} 个题库`,
].join('，'))
</script>

<template>
  <article class="subject-card" :style="{ '--subject-accent': subject.accent }">
    <button type="button" :aria-label="accessibleName" @click="emit('open', subject.id)">
      <span class="subject-card-topline">
        <span class="subject-monogram" aria-hidden="true">{{ subject.name.slice(0, 1).toUpperCase() }}</span>
        <ArrowRight :size="18" aria-hidden="true" />
      </span>
      <span class="subject-card-title">{{ subject.name }}</span>
      <span class="subject-card-description">{{ subject.description }}</span>

      <span class="subject-metrics" aria-hidden="true">
        <span><strong>{{ subject.questionCount }}</strong><small>题目</small></span>
        <span><strong>{{ subject.sourceCount }}</strong><small>来源</small></span>
        <span><strong>{{ subject.bankCount }}</strong><small>题库</small></span>
      </span>

      <span v-if="total" class="type-composition" aria-label="题型构成">
        <span class="composition-bar" aria-hidden="true">
          <i
            v-for="(item, index) in subject.typeBreakdown"
            :key="item.label"
            :class="`tone-${index % 4}`"
            :style="{ flexGrow: item.count }"
          ></i>
        </span>
        <span class="composition-legend">
          <span v-for="item in subject.typeBreakdown" :key="item.label">
            {{ item.label }} {{ item.count }}
          </span>
        </span>
      </span>
    </button>
  </article>
</template>
