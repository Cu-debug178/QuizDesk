import { invoke } from '@tauri-apps/api/core'
import { z } from 'zod'
import {
  attemptResultSchema, bootstrapSchema, importJobDtoSchema, platformAccountStatusSchema,
  profilePreferencesSchema, profileSchema, progressSchema, remoteCourseSchema, remoteSourceSchema,
  sessionReportSchema, sessionSchema,
} from '../types/app'
import type {
  CreateImportJobInput, ProgressStatus, SavePreferencesInput, StartSessionInput, SubmitAttemptInput,
  UpdateCandidateDecisionsInput,
} from '../types/app'

const isTauri = () => '__TAURI_INTERNALS__' in window

/**
 * 是否运行在浏览器演示模式（没有 Rust 后端）。
 *
 * 演示模式下**不会**连接任何真实平台：快捷登录不发送密码、课程与题目
 * 全部是写死的示例数据。界面必须据此显著提示用户，否则演示数据和
 * 真实抓取的数据长得一模一样，无从分辨。
 */
export const isMockBackend = () => !isTauri()

// 浏览器预览专用的 mock 后端，必须懒加载：静态 import 会把约 300KB 的
// 演示题库 JSON 连进桌面端启动包并逐帧解析，而 Tauri 路径一个字节都用不到。
let mockPromise: Promise<typeof import('./browserService')['browserService']> | null = null
const mock = () => (mockPromise ??= import('./browserService').then((m) => m.browserService))

export interface DiscoverSourcesInput {
  courseId: string
  classId: string
  cpi: string
}

export const appService = {
  async bootstrap() {
    const value = isTauri() ? await invoke('bootstrap') : await (await mock()).bootstrap()
    return bootstrapSchema.parse(value)
  },
  async createProfile(name: string) {
    const value = isTauri() ? await invoke('create_profile', { name }) : await (await mock()).createProfile(name)
    return profileSchema.parse(value)
  },
  async activateProfile(profileId: string) {
    const value = isTauri() ? await invoke('activate_profile', { profileId }) : await (await mock()).activateProfile(profileId)
    return bootstrapSchema.parse(value)
  },
  async startSession(input: StartSessionInput) {
    const value = isTauri()
      ? await invoke('start_session', { input })
      : await (await mock()).startSession(input)
    return sessionSchema.parse(value)
  },
  async savePreferences(input: SavePreferencesInput) {
    const value = isTauri()
      ? await invoke('save_preferences', { input })
      : await (await mock()).savePreferences(input)
    return profilePreferencesSchema.parse(value)
  },
  async setSessionPosition(sessionId: string, profileId: string, position: number) {
    const input = { sessionId, profileId, position }
    if (isTauri()) await invoke<void>('set_session_position', { input })
    else await (await mock()).setSessionPosition(input)
  },
  async finishSession(sessionId: string, profileId: string) {
    const input = { sessionId, profileId }
    const value = isTauri()
      ? await invoke('finish_session', { input })
      : await (await mock()).finishSession(sessionId, profileId)
    return sessionReportSchema.parse(value)
  },
  async submitAttempt(input: SubmitAttemptInput) {
    const value = isTauri() ? await invoke('submit_attempt', { input }) : await (await mock()).submitAttempt(input)
    return attemptResultSchema.parse(value)
  },
  async overrideAttempt(attemptId: string, isCorrect: boolean) {
    const input = { attemptId, isCorrect }
    const value = isTauri() ? await invoke('override_attempt', { input }) : await (await mock()).overrideAttempt(input)
    return attemptResultSchema.parse(value)
  },
  async setProgressStatus(profileId: string, questionId: string, status: ProgressStatus) {
    const value = isTauri()
      ? await invoke('set_progress_status', { profileId, questionId, status })
      : await (await mock()).setProgressStatus(profileId, questionId, status)
    return progressSchema.parse(value)
  },

  async createImportJob(input: CreateImportJobInput) {
    const value = isTauri() ? await invoke('create_import_job', { input }) : await (await mock()).createImportJob(input)
    return importJobDtoSchema.parse(value)
  },
  async runImportPipeline(jobId: string) {
    const value = isTauri() ? await invoke('run_import_pipeline', { jobId }) : await (await mock()).runImportPipeline(jobId)
    return importJobDtoSchema.parse(value)
  },
  async getImportJob(jobId: string) {
    const value = isTauri() ? await invoke('get_import_job', { jobId }) : await (await mock()).getImportJob(jobId)
    return importJobDtoSchema.parse(value)
  },
  async listImportJobs(profileId: string) {
    const value = isTauri() ? await invoke('list_import_jobs', { profileId }) : await (await mock()).listImportJobs(profileId)
    return z.array(importJobDtoSchema).parse(value)
  },
  async updateCandidateDecisions(input: UpdateCandidateDecisionsInput) {
    const value = isTauri() ? await invoke('update_candidate_decisions', { input }) : await (await mock()).updateCandidateDecisions(input)
    return importJobDtoSchema.parse(value)
  },
  async commitImportJob(jobId: string) {
    const value = isTauri() ? await invoke('commit_import_job', { jobId }) : await (await mock()).commitImportJob(jobId)
    return importJobDtoSchema.parse(value)
  },
  async cancelImportJob(jobId: string) {
    const value = isTauri() ? await invoke('cancel_import_job', { jobId }) : await (await mock()).cancelImportJob(jobId)
    return importJobDtoSchema.parse(value)
  },

  // ── Chaoxing platform ──

  async getPlatformAccountStatus() {
    const value = isTauri()
      ? await invoke('get_platform_account_status')
      : await (await mock()).getPlatformAccountStatus()
    return platformAccountStatusSchema.parse(value)
  },
  async openChaoxingLogin() {
    if (isTauri()) await invoke<void>('open_chaoxing_login')
    else await (await mock()).openChaoxingLogin()
  },
  async completeChaoxingLogin() {
    const value = isTauri()
      ? await invoke('complete_chaoxing_login')
      : await (await mock()).completeChaoxingLogin()
    return platformAccountStatusSchema.parse(value)
  },
  async quickChaoxingLogin(phone: string, password: string) {
    const value = isTauri()
      ? await invoke('quick_chaoxing_login', { input: { phone, password } })
      : await (await mock()).quickChaoxingLogin(phone, password)
    return platformAccountStatusSchema.parse(value)
  },
  async discoverChaoxingAccount() {
    const value = isTauri()
      ? await invoke('discover_chaoxing_account')
      : await (await mock()).discoverChaoxingAccount()
    return platformAccountStatusSchema.parse(value)
  },
  async disconnectPlatformAccount() {
    const value = isTauri()
      ? await invoke('disconnect_platform_account')
      : await (await mock()).disconnectPlatformAccount()
    return platformAccountStatusSchema.parse(value)
  },
  async discoverChaoxingCourses() {
    const value = isTauri()
      ? await invoke('discover_chaoxing_courses')
      : await (await mock()).discoverChaoxingCourses()
    return z.array(remoteCourseSchema).parse(value)
  },
  async discoverChaoxingSelfTests(input: DiscoverSourcesInput) {
    const value = isTauri()
      ? await invoke('discover_chaoxing_self_tests', { input })
      : await (await mock()).discoverChaoxingSelfTests(input)
    return z.array(remoteSourceSchema).parse(value)
  },
  async discoverChaoxingAssignments(input: DiscoverSourcesInput) {
    const value = isTauri()
      ? await invoke('discover_chaoxing_assignments', { input })
      : await (await mock()).discoverChaoxingAssignments(input)
    return z.array(remoteSourceSchema).parse(value)
  },
}
