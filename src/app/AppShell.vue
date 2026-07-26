<script setup lang="ts">
import { computed } from 'vue'
import { RouterLink, useRoute } from 'vue-router'
import {
  Brain,
  Download,
  Library,
  Plus,
  Settings,
  UserRound,
  X,
} from 'lucide-vue-next'
import { useWorkspaceStore } from '../stores/workspace'

const workspace = useWorkspaceStore()
const route = useRoute()
const firstSubjectPath = computed(() => workspace.subjects[0]
  ? `/subjects/${workspace.subjects[0].id}`
  : '/subjects')

function changeProfile(event: Event) {
  void workspace.activateProfile((event.target as HTMLSelectElement).value)
}

function createProfile() {
  const name = window.prompt('新档案名称')
  if (name?.trim()) void workspace.createProfile(name)
}
</script>

<template>
  <div class="application-frame">
    <header class="app-header">
      <RouterLink class="app-brand" to="/subjects" aria-label="QuizDesk 学科主页">
        <span class="app-brand-mark"><Brain :size="20" aria-hidden="true" /></span>
        <span><strong>QuizDesk</strong><small>本地学习工作台</small></span>
      </RouterLink>

      <nav class="primary-navigation" aria-label="主导航">
        <RouterLink to="/subjects" :class="{ active: route.path === '/subjects' }">学科</RouterLink>
        <RouterLink :to="firstSubjectPath" :class="{ active: route.path.startsWith('/subjects/') }">
          <Library :size="15" aria-hidden="true" />题库
        </RouterLink>
        <RouterLink to="/import" :class="{ active: route.path.startsWith('/import') }">
          <Download :size="15" aria-hidden="true" />导入
        </RouterLink>
      </nav>

      <div class="header-actions">
        <label class="profile-switcher">
          <UserRound :size="15" aria-hidden="true" />
          <span class="sr-only">学习档案</span>
          <select :value="workspace.activeProfileId" @change="changeProfile">
            <option v-for="profile in workspace.profiles" :key="profile.id" :value="profile.id">
              {{ profile.name }}
            </option>
          </select>
        </label>
        <button class="icon-button" type="button" title="新建学习档案" @click="createProfile">
          <Plus :size="17" aria-hidden="true" />
        </button>
        <RouterLink class="icon-button" to="/settings/shortcuts" title="快捷键与选项设置">
          <Settings :size="17" aria-hidden="true" />
        </RouterLink>
      </div>
    </header>

    <div v-if="workspace.operationError" class="global-notice" role="alert">
      <span>{{ workspace.operationError }}</span>
      <button type="button" title="关闭" @click="workspace.operationError = ''">
        <X :size="15" aria-hidden="true" />
      </button>
    </div>

    <main class="app-content">
      <slot />
    </main>
  </div>
</template>
