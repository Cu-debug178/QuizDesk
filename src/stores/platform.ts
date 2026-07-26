import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { appService } from '../services/appService'
import type { ImportSourceInput, PlatformAccountStatus, RemoteCourse, RemoteSource } from '../types/app'

export const usePlatformStore = defineStore('platform', () => {
  const account = ref<PlatformAccountStatus | null>(null)
  const courses = ref<RemoteCourse[]>([])
  const selectedCourse = ref<RemoteCourse | null>(null)
  const sources = ref<RemoteSource[]>([])
  const selectedSourceIds = ref<Set<string>>(new Set())
  const loading = ref(false)
  const busyMessage = ref('')
  const error = ref('')

  const connected = computed(() => account.value?.status === 'connected')
  const selectedSources = computed(() => sources.value.filter((s) => selectedSourceIds.value.has(s.id)))

  function fail(cause: unknown) {
    error.value = cause instanceof Error ? cause.message : String(cause)
  }

  async function refreshStatus() {
    error.value = ''
    try {
      account.value = await appService.getPlatformAccountStatus()
    } catch (cause) {
      fail(cause)
    }
  }

  async function openWebviewLogin() {
    error.value = ''
    try {
      await appService.openChaoxingLogin()
    } catch (cause) {
      fail(cause)
    }
  }

  async function completeWebviewLogin() {
    loading.value = true
    busyMessage.value = '正在校验登录状态...'
    error.value = ''
    try {
      account.value = await appService.completeChaoxingLogin()
    } catch (cause) {
      fail(cause)
    } finally {
      loading.value = false
      busyMessage.value = ''
    }
  }

  async function quickLogin(phone: string, password: string) {
    loading.value = true
    busyMessage.value = '正在登录...'
    error.value = ''
    try {
      account.value = await appService.quickChaoxingLogin(phone, password)
      return connected.value
    } catch (cause) {
      fail(cause)
      return false
    } finally {
      loading.value = false
      busyMessage.value = ''
    }
  }

  async function disconnect() {
    error.value = ''
    try {
      account.value = await appService.disconnectPlatformAccount()
      courses.value = []
      selectedCourse.value = null
      sources.value = []
      selectedSourceIds.value = new Set()
    } catch (cause) {
      fail(cause)
    }
  }

  async function loadCourses() {
    loading.value = true
    busyMessage.value = '正在获取课程...'
    error.value = ''
    try {
      courses.value = await appService.discoverChaoxingCourses()
    } catch (cause) {
      fail(cause)
    } finally {
      loading.value = false
      busyMessage.value = ''
    }
  }

  async function selectCourse(course: RemoteCourse) {
    selectedCourse.value = course
    sources.value = []
    selectedSourceIds.value = new Set()
    loading.value = true
    busyMessage.value = '正在获取自测与作业...'
    error.value = ''
    try {
      const input = { courseId: course.courseId, classId: course.classId, cpi: course.cpi }
      const [selfTests, assignments] = await Promise.all([
        appService.discoverChaoxingSelfTests(input),
        appService.discoverChaoxingAssignments(input),
      ])
      sources.value = [...selfTests, ...assignments]
    } catch (cause) {
      fail(cause)
    } finally {
      loading.value = false
      busyMessage.value = ''
    }
  }

  function toggleSource(sourceId: string) {
    const next = new Set(selectedSourceIds.value)
    if (next.has(sourceId)) next.delete(sourceId)
    else next.add(sourceId)
    selectedSourceIds.value = next
  }

  function buildSourceInputs(): ImportSourceInput[] {
    const course = selectedCourse.value
    if (!course) return []
    return selectedSources.value.map((source) => ({
      id: source.id,
      courseId: course.courseId,
      classId: course.classId,
      cpi: course.cpi,
      remoteKind: source.remoteKind,
      title: source.title,
      questionCount: source.questionCount,
      remoteUrlRedacted: source.remoteUrlRedacted,
    }))
  }

  function reset() {
    courses.value = []
    selectedCourse.value = null
    sources.value = []
    selectedSourceIds.value = new Set()
    error.value = ''
  }

  return {
    account,
    courses,
    selectedCourse,
    sources,
    selectedSourceIds,
    selectedSources,
    loading,
    busyMessage,
    error,
    connected,
    refreshStatus,
    openWebviewLogin,
    completeWebviewLogin,
    quickLogin,
    disconnect,
    loadCourses,
    selectCourse,
    toggleSource,
    buildSourceInputs,
    reset,
  }
})
