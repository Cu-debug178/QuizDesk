<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import {
  AlertCircle, ArrowLeft, ArrowRight, BookOpen, Brain, Check, CheckCircle2,
  ChevronRight, CircleHelp, Command, GraduationCap, Library, Plus, RefreshCw,
  Search, Settings2, Shuffle, Target, X, XCircle,
} from 'lucide-vue-next'
import { installKeyboardActions } from './actions/keyboard'
import { useQuizStore } from './stores/quiz'
import type { QuizMode } from './types/app'

const store = useQuizStore()
const commandQuery = ref('')
let removeKeyboardActions: (() => void) | undefined

const progressPercent = computed(() => store.quizQuestions.length
  ? Math.round(((store.currentIndex + 1) / store.quizQuestions.length) * 100)
  : 0)

const modes: { id: QuizMode; label: string; icon: typeof Target }[] = [
  { id: 'quiz', label: '测验', icon: Target },
  { id: 'study', label: '学习', icon: BookOpen },
  { id: 'mistakes', label: '错题', icon: AlertCircle },
]

const commands = computed(() => [
  { label: '重新按当前条件抽题', hint: 'Enter', run: () => store.startQuiz() },
  { label: '切换到测验模式', hint: '', run: () => store.changeMode('quiz') },
  { label: '切换到学习模式', hint: '', run: () => store.changeMode('study') },
  { label: '切换到错题模式', hint: '', run: () => store.changeMode('mistakes') },
  { label: '创建学习档案', hint: '', run: createProfile },
  { label: '查看快捷键', hint: '?', run: () => { store.helpOpen = true } },
].filter((command) => command.label.toLowerCase().includes(commandQuery.value.toLowerCase())))

onMounted(async () => {
  removeKeyboardActions = installKeyboardActions(store)
  await store.initialize()
})

onBeforeUnmount(() => removeKeyboardActions?.())

watch(() => store.currentQuestion?.id, async () => {
  await nextTick()
  if (store.currentQuestion?.questionType === 'fill_blank' && !store.revealed) {
    document.querySelector<HTMLTextAreaElement>('#fill-answer')?.focus()
  }
})

async function createProfile() {
  store.commandPaletteOpen = false
  const name = window.prompt('新档案名称')
  if (name?.trim()) await store.createProfile(name)
}

async function runCommand(command: { run: () => void | Promise<void> }) {
  store.commandPaletteOpen = false
  commandQuery.value = ''
  await command.run()
}

function cleanOption(content: string) {
  return content.replace(/^\s*[A-Z]\s*[.．、]\s*/i, '')
}

function formatDuration(elapsedMs: number) {
  const seconds = Math.round(elapsedMs / 1000)
  return seconds < 60 ? `${seconds} 秒` : `${Math.floor(seconds / 60)} 分 ${seconds % 60} 秒`
}
</script>

<template>
  <div v-if="store.loading" class="loading-screen">
    <Brain :size="30" aria-hidden="true" />
    <span>正在准备本地题库</span>
  </div>

  <div v-else-if="store.error && !store.data" class="error-screen">
    <AlertCircle :size="32" aria-hidden="true" />
    <h1>应用初始化失败</h1>
    <p>{{ store.error }}</p>
    <button class="primary-button" type="button" @click="store.initialize">
      <RefreshCw :size="17" />重试
    </button>
  </div>

  <div v-else class="app-shell">
    <aside class="sidebar" aria-label="刷题控制">
      <header class="brand">
        <div class="brand-mark"><Brain :size="22" /></div>
        <div><strong>QuizDesk</strong><span>本地刷题系统</span></div>
      </header>

      <section class="profile-control">
        <label for="profile-select">学习档案</label>
        <div class="inline-control">
          <select id="profile-select" :value="store.data?.activeProfileId" @change="store.activateProfile(($event.target as HTMLSelectElement).value)">
            <option v-for="profile in store.data?.profiles" :key="profile.id" :value="profile.id">{{ profile.name }}</option>
          </select>
          <button class="icon-button" type="button" title="新建学习档案" @click="createProfile"><Plus :size="17" /></button>
        </div>
      </section>

      <nav class="mode-tabs" aria-label="刷题模式">
        <button
          v-for="item in modes" :key="item.id" type="button"
          :class="['mode-button', { active: store.mode === item.id }]"
          @click="store.changeMode(item.id)"
        >
          <component :is="item.icon" :size="17" />{{ item.label }}
        </button>
      </nav>

      <section class="filters">
        <div class="section-heading"><Settings2 :size="15" />抽题条件</div>
        <label for="source-filter">来源</label>
        <select id="source-filter" v-model="store.sourceFilter" @change="store.startQuiz">
          <option value="all">全部来源</option>
          <option v-for="source in store.sources" :key="source" :value="source">{{ source }}</option>
        </select>

        <label for="type-filter">题型</label>
        <select id="type-filter" v-model="store.typeFilter" @change="store.startQuiz">
          <option value="all">全部题型</option>
          <option v-for="type in store.types" :key="type" :value="type">{{ type }}</option>
        </select>

        <label for="question-search">关键词</label>
        <div class="search-control">
          <Search :size="15" aria-hidden="true" />
          <input id="question-search" v-model="store.keyword" placeholder="搜索题干或选项" @keydown.enter="store.startQuiz" />
        </div>

        <div class="draw-row">
          <label class="checkbox-control"><input v-model="store.random" type="checkbox" /><Shuffle :size="15" />随机</label>
          <label class="count-control">数量<input v-model.number="store.drawCount" type="number" min="1" :max="store.data?.questions.length" /></label>
        </div>
        <button class="primary-button full-width" type="button" @click="store.startQuiz">
          <RefreshCw :size="16" />开始本组
        </button>
      </section>

      <footer class="sidebar-footer">
        <button type="button" @click="store.commandPaletteOpen = true"><Command :size="15" />命令面板<span>Ctrl K</span></button>
        <button type="button" @click="store.helpOpen = true"><CircleHelp :size="15" />快捷键<span>?</span></button>
      </footer>
    </aside>

    <main class="workspace">
      <header class="workspace-header">
        <div>
          <span class="eyebrow"><Library :size="14" />{{ store.bank?.name }}</span>
          <h1>{{ store.mode === 'study' ? '学习模式' : store.mode === 'mistakes' ? '错题复习' : '专项测验' }}</h1>
        </div>
        <div class="header-summary">
          <span>{{ store.data?.questions.length }} 题</span>
          <span>{{ store.data?.sourceFileCount }} 份来源</span>
        </div>
      </header>

      <div v-if="store.error && store.data" class="inline-error" role="alert">
        <AlertCircle :size="16" /><span>{{ store.error }}</span>
        <button type="button" title="关闭" @click="store.error = ''"><X :size="15" /></button>
      </div>

      <section v-if="store.sessionReport" class="session-report">
        <CheckCircle2 :size="34" />
        <span>本组已完成</span>
        <h2>{{ store.sessionReport.accuracy }}% 正确率</h2>
        <dl>
          <div><dt>题目</dt><dd>{{ store.sessionReport.questionCount }}</dd></div>
          <div><dt>作答</dt><dd>{{ store.sessionReport.attempts }}</dd></div>
          <div><dt>正确</dt><dd>{{ store.sessionReport.correct }}</dd></div>
          <div><dt>错误</dt><dd>{{ store.sessionReport.wrong }}</dd></div>
          <div><dt>用时</dt><dd>{{ formatDuration(store.sessionReport.elapsedMs) }}</dd></div>
        </dl>
        <button class="primary-button" type="button" @click="store.startQuiz"><RefreshCw :size="16" />再练一组</button>
      </section>

      <div v-else-if="store.quizQuestions.length === 0" class="empty-state">
        <Search :size="30" />
        <h2>{{ store.mode === 'mistakes' ? '当前没有错题' : '没有符合条件的题目' }}</h2>
        <p>修改左侧筛选条件后重新抽题。</p>
      </div>

      <template v-else-if="store.currentQuestion">
        <div class="progress-line"><span :style="{ width: `${progressPercent}%` }"></span></div>
        <section class="question-workspace" aria-live="polite">
          <div class="question-meta">
            <div class="meta-tags">
              <span>{{ store.currentQuestion.source }}</span>
              <span>{{ store.currentQuestion.typeLabel }}</span>
              <span v-if="store.currentQuestion.answerStatus === 'student_marked_unverified'" class="warning-tag">答案待核验</span>
              <span v-if="store.currentQuestion.answerStatus === 'missing'" class="danger-tag">缺少官方答案</span>
            </div>
            <strong>{{ store.currentIndex + 1 }} / {{ store.quizQuestions.length }}</strong>
          </div>

          <pre class="question-stem">{{ store.currentQuestion.stem }}</pre>

          <div v-if="store.currentQuestion.options.length" class="option-list">
            <button
              v-for="option in store.currentQuestion.options" :key="option.key" type="button"
              :class="['option-button', { selected: store.selected.includes(option.key) }]"
              :aria-pressed="store.selected.includes(option.key)"
              :disabled="store.revealed || store.submitting"
              @click="store.selectOption(option.key)"
            >
              <kbd>{{ option.key }}</kbd><span>{{ cleanOption(option.content) }}</span>
              <Check v-if="store.selected.includes(option.key)" :size="17" />
            </button>
          </div>

          <div v-else class="fill-area">
            <label for="fill-answer">你的答案</label>
            <textarea id="fill-answer" v-model="store.textAnswer" :disabled="store.revealed || store.submitting" rows="3" placeholder="输入答案，Enter 提交，Shift+Enter 换行"></textarea>
            <button v-if="!store.revealed" class="primary-button" type="button" :disabled="!store.textAnswer.trim()" @click="store.submit()">
              提交答案<ChevronRight :size="17" />
            </button>
          </div>

          <section v-if="store.revealed" :class="['answer-panel', store.result === true ? 'correct' : store.result === false ? 'wrong' : 'pending']">
            <div class="answer-heading">
              <CheckCircle2 v-if="store.result === true" :size="20" />
              <XCircle v-else-if="store.result === false" :size="20" />
              <CircleHelp v-else :size="20" />
              <strong>{{ store.result === true ? '回答正确' : store.result === false ? '回答错误' : '请手动判断' }}</strong>
            </div>
            <div class="answer-content">
              <span>参考答案</span>
              <strong>{{ store.currentQuestion.answer || '原资料未提供官方答案' }}</strong>
            </div>
            <p v-if="store.currentQuestion.analysis" class="analysis">{{ store.currentQuestion.analysis }}</p>
            <div v-if="store.result === null || (store.currentQuestion.questionType === 'fill_blank' && store.result === false)" class="manual-grade">
              <button type="button" @click="store.submit(true)"><Check :size="16" />判为正确 <kbd>C</kbd></button>
              <button type="button" @click="store.submit(false)"><X :size="16" />判为错误 <kbd>X</kbd></button>
            </div>
          </section>
        </section>

        <footer class="question-footer">
          <div class="status-actions">
            <button :class="{ active: store.currentQuestion.progress.status === 'mastered' }" type="button" @click="store.setStatus('mastered')">掌握 <kbd>M</kbd></button>
            <button :class="{ active: store.currentQuestion.progress.status === 'weak' }" type="button" @click="store.setStatus('weak')">不熟 <kbd>W</kbd></button>
            <button :class="{ active: store.currentQuestion.progress.status === 'mistake' }" type="button" @click="store.setStatus('mistake')">错题 <kbd>E</kbd></button>
          </div>
          <div class="navigation-actions">
            <button class="icon-button" type="button" title="上一题 (K)" :disabled="store.currentIndex === 0" @click="store.previous"><ArrowLeft :size="18" /></button>
            <button v-if="!store.revealed" type="button" @click="store.reveal">查看答案 <kbd>R</kbd></button>
            <button class="next-button" type="button" :disabled="store.submitting || (store.currentIndex >= store.quizQuestions.length - 1 && !store.revealed)" @click="store.next">
              {{ store.currentIndex >= store.quizQuestions.length - 1 ? '完成本组' : '下一题' }}
              <CheckCircle2 v-if="store.currentIndex >= store.quizQuestions.length - 1" :size="17" />
              <ArrowRight v-else :size="17" />
            </button>
          </div>
        </footer>
      </template>
    </main>

    <aside class="insights" aria-label="学习统计">
      <div class="insight-heading"><GraduationCap :size="17" />本档案统计</div>
      <dl class="stat-grid">
        <div><dt>作答</dt><dd>{{ store.stats.attempts }}</dd></div>
        <div><dt>正确率</dt><dd>{{ store.stats.accuracy }}%</dd></div>
        <div><dt>错题</dt><dd>{{ store.stats.mistakes }}</dd></div>
        <div><dt>已掌握</dt><dd>{{ store.stats.mastered }}</dd></div>
      </dl>
      <div class="current-progress" v-if="store.currentQuestion">
        <span>当前题记录</span>
        <dl>
          <div><dt>已答</dt><dd>{{ store.currentQuestion.progress.attempts }}</dd></div>
          <div><dt>连续正确</dt><dd>{{ store.currentQuestion.progress.consecutiveCorrect }}</dd></div>
        </dl>
      </div>
      <div class="data-note">
        <Brain :size="17" />
        <p>数据保存在本机。当前标记了 {{ store.data?.duplicateGroupCount }} 组重复候选。</p>
      </div>
    </aside>
  </div>

  <div v-if="store.commandPaletteOpen" class="dialog-backdrop" @click.self="store.commandPaletteOpen = false">
    <section class="command-dialog" role="dialog" aria-modal="true" aria-label="命令面板">
      <div class="command-search"><Search :size="17" /><input v-model="commandQuery" autofocus placeholder="输入命令" /></div>
      <button v-for="command in commands" :key="command.label" type="button" @click="runCommand(command)">
        <span>{{ command.label }}</span><kbd v-if="command.hint">{{ command.hint }}</kbd>
      </button>
    </section>
  </div>

  <div v-if="store.helpOpen" class="dialog-backdrop" @click.self="store.helpOpen = false">
    <section class="help-dialog" role="dialog" aria-modal="true" aria-labelledby="shortcut-title">
      <header><h2 id="shortcut-title">键盘快捷键</h2><button class="icon-button" type="button" title="关闭" @click="store.helpOpen = false"><X :size="18" /></button></header>
      <dl>
        <div><dt><kbd>A-D</kbd> / <kbd>1-4</kbd></dt><dd>选择选项</dd></div>
        <div><dt><kbd>Enter</kbd></dt><dd>提交或下一题</dd></div>
        <div><dt><kbd>J</kbd> / <kbd>K</kbd></dt><dd>下一题 / 上一题</dd></div>
        <div><dt><kbd>R</kbd></dt><dd>查看答案</dd></div>
        <div><dt><kbd>C</kbd> / <kbd>X</kbd></dt><dd>手动判对 / 判错</dd></div>
        <div><dt><kbd>M</kbd> / <kbd>W</kbd> / <kbd>E</kbd></dt><dd>掌握 / 不熟 / 错题</dd></div>
        <div><dt><kbd>/</kbd></dt><dd>搜索题目</dd></div>
        <div><dt><kbd>Ctrl K</kbd></dt><dd>打开命令面板</dd></div>
      </dl>
    </section>
  </div>
</template>
