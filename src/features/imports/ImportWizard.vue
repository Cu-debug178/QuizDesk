<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { ArrowLeft, BookOpen, Check, FileText, LogOut, MonitorSmartphone, RefreshCw } from 'lucide-vue-next'
import { isMockBackend } from '../../services/appService'
import { usePlatformStore } from '../../stores/platform'
import { useWorkspaceStore } from '../../stores/workspace'
import type { RemoteCourse } from '../../types/app'
import { sourceKindLabel } from './importPresentation'

const emit = defineEmits<{
  created: [jobId: string]
}>()

const platform = usePlatformStore()
const workspace = useWorkspaceStore()

type Step = 'login' | 'courses' | 'sources'
const step = ref<Step>('login')
const phone = ref('')
const password = ref('')
const targetBankId = ref('')
const creating = ref(false)
const mockMode = isMockBackend()

const availableBanks = computed(() =>
  workspace.banks.filter((bank) => workspace.subjectById.get(bank.subjectId) !== undefined),
)

onMounted(async () => {
  await platform.refreshStatus()
  if (platform.connected) {
    step.value = 'courses'
    await platform.loadCourses()
  }
})


async function submitQuickLogin() {
  if (!phone.value.trim() || !password.value) return
  const ok = await platform.quickLogin(phone.value.trim(), password.value)
  password.value = ''
  if (ok) {
    step.value = 'courses'
    await platform.loadCourses()
  }
}

async function completeWebviewLogin() {
  await platform.completeWebviewLogin()
  if (platform.connected) {
    step.value = 'courses'
    await platform.loadCourses()
  }
}

async function pickCourse(course: RemoteCourse) {
  await platform.selectCourse(course)
  step.value = 'sources'
}

async function disconnect() {
  await platform.disconnect()
  step.value = 'login'
}

/** 返回上一步。登录步是第一步，所以从课程页回退等于回到登录页。 */
function goBack() {
  if (step.value === 'sources') step.value = 'courses'
  else if (step.value === 'courses') step.value = 'login'
}

async function startImport() {
  const sources = platform.buildSourceInputs()
  if (!sources.length || !targetBankId.value) return
  creating.value = true
  try {
    const { useImportsStore } = await import('../../stores/imports')
    const imports = useImportsStore()
    const job = await imports.createJob({
      profileId: workspace.activeProfileId,
      bankId: targetBankId.value,
      accountId: 'chaoxing-account',
      provider: 'chaoxing',
      sources,
    })
    if (job) {
      platform.reset()
      emit('created', job.id)
    }
  } finally {
    creating.value = false
  }
}
</script>

<template>
  <div class="wizard">
    <ol class="steps">
      <li class="step-chip" :class="{ active: step === 'login' }" :aria-current="step === 'login' ? 'step' : undefined">1 · 登录</li>
      <li class="step-chip" :class="{ active: step === 'courses' }" :aria-current="step === 'courses' ? 'step' : undefined">2 · 选择课程</li>
      <li class="step-chip" :class="{ active: step === 'sources' }" :aria-current="step === 'sources' ? 'step' : undefined">3 · 选择来源</li>
    </ol>

    <!-- 演示模式必须显眼：这里的“登录”不发密码、课程与题目全是假数据，
         不提示的话和真实抓取结果长得一模一样。 -->
    <div v-if="mockMode" class="mock-banner" role="status">
      <MonitorSmartphone :size="16" aria-hidden="true" />
      <div>
        <strong>浏览器演示模式 · 数据均为示例</strong>
        <p>此模式不会连接学习通，输入的密码不会发送到任何地方。要导入真实题目，请运行桌面版：<code>npm run tauri dev</code></p>
      </div>
    </div>

    <div v-if="platform.error" class="error-banner" role="alert">{{ platform.error }}</div>
    <div v-if="platform.loading" class="busy">
      <RefreshCw :size="15" class="spin" aria-hidden="true" />
      {{ platform.busyMessage || '处理中...' }}
    </div>

    <!-- Step 1: login -->
    <section v-if="step === 'login'" class="panel">
      <div v-if="platform.connected" class="connected-row">
        <Check :size="16" aria-hidden="true" />
        <span>已连接学习通：{{ platform.account?.displayName || '当前账号' }}</span>
        <button type="button" class="link-button" @click="disconnect">
          <LogOut :size="14" aria-hidden="true" /> 断开
        </button>
      </div>

      <template v-else>
        <h2>手机号快速登录</h2>
        <form class="quick-login" @submit.prevent="submitQuickLogin">
          <input v-model="phone" type="tel" placeholder="手机号" autocomplete="username" />
          <input v-model="password" type="password" placeholder="密码" autocomplete="current-password" />
          <button type="submit" class="primary-action" :disabled="platform.loading || !phone.trim() || !password">
            登录
          </button>
        </form>

        <div class="divider"><span>或</span></div>

        <div class="webview-login">
          <p>使用学习通网页登录（支持扫码 / 验证码）：</p>
          <div class="webview-actions">
            <button type="button" class="secondary-action" @click="platform.openWebviewLogin()">打开登录窗口</button>
            <button type="button" class="primary-action" @click="completeWebviewLogin" :disabled="platform.loading">
              我已登录，继续
            </button>
          </div>
        </div>
      </template>
    </section>

    <!-- Step 2: courses -->
    <section v-else-if="step === 'courses'" class="panel">
      <div class="panel-head">
        <button type="button" class="link-button" @click="goBack">
          <ArrowLeft :size="14" aria-hidden="true" /> 返回登录
        </button>
        <h2>选择课程</h2>
        <button type="button" class="link-button" @click="platform.loadCourses()">
          <RefreshCw :size="14" aria-hidden="true" /> 刷新
        </button>
      </div>
      <div v-if="!platform.courses.length && !platform.loading" class="empty">未发现课程。</div>
      <ul class="course-list">
        <!-- 真按钮：div/li + tabindex 对读屏器只是静态文本，Space 还会滚动页面 -->
        <li v-for="course in platform.courses" :key="course.id">
          <button type="button" class="course-item" :disabled="platform.loading" @click="pickCourse(course)">
            <BookOpen :size="18" aria-hidden="true" />
            <div class="course-text">
              <span class="course-name">{{ course.name }}</span>
              <span class="course-sub">{{ course.className ?? '' }} · {{ course.schoolName ?? '' }}</span>
            </div>
            <span class="course-count">{{ course.sourceCount }} 项</span>
          </button>
        </li>
      </ul>
    </section>

    <!-- Step 3: sources -->
    <section v-else class="panel">
      <div class="panel-head">
        <button type="button" class="link-button" @click="goBack">
          <ArrowLeft :size="14" aria-hidden="true" /> 返回课程
        </button>
        <h2>{{ platform.selectedCourse?.name }}</h2>
      </div>

      <div v-if="!platform.sources.length && !platform.loading" class="empty">该课程暂无可导入的自测或作业。</div>

      <ul class="source-list">
        <li v-for="source in platform.sources" :key="source.id" class="source-item">
          <label>
            <input
              type="checkbox"
              :checked="platform.selectedSourceIds.has(source.id)"
              @change="platform.toggleSource(source.id)"
            />
            <FileText :size="16" aria-hidden="true" />
            <span class="source-kind" :class="`kind-${source.remoteKind}`">{{ sourceKindLabel(source.remoteKind) }}</span>
            <span class="source-title">{{ source.title }}</span>
            <span v-if="source.questionCount !== null" class="source-count">{{ source.questionCount }} 题</span>
          </label>
        </li>
      </ul>

      <div class="commit-bar">
        <label class="bank-select">
          <span class="sr-only">目标题库</span>
          <select v-model="targetBankId">
            <option value="" disabled>选择目标题库</option>
            <option v-for="bank in availableBanks" :key="bank.id" :value="bank.id">
              {{ workspace.subjectById.get(bank.subjectId)?.name ?? '' }} / {{ bank.name }}
            </option>
          </select>
        </label>
        <button
          type="button"
          class="primary-action"
          :disabled="creating || !platform.selectedSources.length || !targetBankId"
          @click="startImport"
        >
          {{ creating ? '创建中...' : `创建导入任务（${platform.selectedSources.length} 项）` }}
        </button>
      </div>
    </section>
  </div>
</template>

<style scoped>
.wizard { display: flex; flex-direction: column; gap: 16px; }
.mock-banner {
  display: flex; align-items: flex-start; gap: 10px; padding: 12px 14px;
  border: 1px solid var(--amber); border-radius: 8px;
  background: var(--amber-soft); color: var(--amber);
}
.mock-banner strong { display: block; font-size: 13px; }
.mock-banner p { margin: 4px 0 0; font-size: 12px; line-height: 1.6; }
.mock-banner code {
  padding: 1px 5px; border-radius: 4px;
  background: rgb(255 255 255 / 0.6); font-size: 12px;
}
.steps { display: flex; gap: 8px; margin: 0; padding: 0; list-style: none; }
.step-chip {
  font-size: 12px; padding: 4px 10px; border-radius: 999px;
  background: var(--green-soft); color: var(--muted);
}
.step-chip.active { background: var(--green); color: white; }
.error-banner {
  padding: 10px 14px; background: var(--coral-soft); border: 1px solid #e9c3bd;
  border-radius: 8px; font-size: 14px; color: var(--coral);
}
.busy { display: flex; align-items: center; gap: 6px; font-size: 13px; color: var(--muted); }
.panel { border: 1px solid var(--line); border-radius: 10px; padding: 18px; }
.panel-head { display: flex; align-items: center; justify-content: space-between; gap: 12px; margin-bottom: 12px; }
.panel h2 { font-size: 16px; margin: 0 0 12px; }
.panel-head h2 { margin: 0; }
.connected-row { display: flex; align-items: center; gap: 8px; font-size: 14px; color: var(--green-deep); }
.quick-login { display: flex; gap: 8px; flex-wrap: wrap; }
.quick-login input {
  flex: 1; min-width: 140px; padding: 9px 12px; border: 1px solid var(--line);
  border-radius: 6px; font-size: 14px;
}
.divider { display: flex; align-items: center; gap: 10px; margin: 16px 0; color: var(--muted); font-size: 12px; }
.divider::before, .divider::after { content: ''; flex: 1; height: 1px; background: var(--line); }
.webview-login p { font-size: 13px; color: var(--muted); margin: 0 0 10px; }
.webview-actions { display: flex; gap: 10px; flex-wrap: wrap; }
.course-list, .source-list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; }
.course-item {
  display: flex; align-items: center; gap: 12px; padding: 12px; width: 100%;
  font: inherit; color: inherit; background: transparent; text-align: left;
  border: 1px solid var(--line); border-radius: 8px; cursor: pointer;
}
.course-item:hover { border-color: var(--green); }
.course-text { display: flex; flex-direction: column; flex: 1; }
.course-name { font-weight: 600; font-size: 14px; }
.course-sub { font-size: 12px; color: var(--muted); }
.course-count { font-size: 12px; color: var(--muted); }
.source-item label { display: flex; align-items: center; gap: 10px; padding: 10px 12px; border: 1px solid var(--line); border-radius: 8px; cursor: pointer; font-size: 14px; }
.source-kind { font-size: 11px; padding: 2px 8px; border-radius: 999px; background: var(--blue-soft); color: var(--blue); }
.source-kind.kind-completed_assignment { background: var(--green-soft); color: var(--green-deep); }
.source-title { flex: 1; }
.source-count { font-size: 12px; color: var(--muted); }
.commit-bar { display: flex; justify-content: flex-end; align-items: center; gap: 12px; margin-top: 16px; }
.bank-select select { padding: 8px 12px; border: 1px solid var(--line); border-radius: 6px; font-size: 14px; }
.empty { padding: 20px; text-align: center; color: var(--muted); font-size: 14px; }
.primary-action {
  display: inline-flex; align-items: center; gap: 6px; padding: 9px 18px; border: none;
  border-radius: 8px; background: var(--green); color: white; font-size: 14px;
  font-weight: 600; cursor: pointer;
}
.primary-action:disabled { opacity: 0.5; cursor: not-allowed; }
.secondary-action {
  padding: 9px 18px; border: 1px solid var(--line); border-radius: 8px;
  background: transparent; font-size: 14px; cursor: pointer; color: var(--ink);
}
.link-button {
  display: inline-flex; align-items: center; gap: 4px; border: none; background: transparent;
  color: var(--green); font-size: 13px; cursor: pointer; padding: 0;
}
.spin { animation: spin 1s linear infinite; }
@keyframes spin { from { transform: rotate(0deg); } to { transform: rotate(360deg); } }
</style>
