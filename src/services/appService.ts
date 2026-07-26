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
import { browserService } from './browserService'

const isTauri = () => '__TAURI_INTERNALS__' in window

export interface DiscoverSourcesInput {
  courseId: string
  classId: string
  cpi: string
}

export const appService = {
  async bootstrap() {
    const value = isTauri() ? await invoke('bootstrap') : await browserService.bootstrap()
    return bootstrapSchema.parse(value)
  },
  async createProfile(name: string) {
    const value = isTauri() ? await invoke('create_profile', { name }) : await browserService.createProfile(name)
    return profileSchema.parse(value)
  },
  async activateProfile(profileId: string) {
    const value = isTauri() ? await invoke('activate_profile', { profileId }) : await browserService.activateProfile(profileId)
    return bootstrapSchema.parse(value)
  },
  async startSession(input: StartSessionInput) {
    const value = isTauri()
      ? await invoke('start_session', { input })
      : await browserService.startSession(input)
    return sessionSchema.parse(value)
  },
  async savePreferences(input: SavePreferencesInput) {
    const value = isTauri()
      ? await invoke('save_preferences', { input })
      : await browserService.savePreferences(input)
    return profilePreferencesSchema.parse(value)
  },
  async setSessionPosition(sessionId: string, profileId: string, position: number) {
    const input = { sessionId, profileId, position }
    if (isTauri()) await invoke<void>('set_session_position', { input })
    else await browserService.setSessionPosition(input)
  },
  async finishSession(sessionId: string, profileId: string) {
    const input = { sessionId, profileId }
    const value = isTauri()
      ? await invoke('finish_session', { input })
      : await browserService.finishSession(sessionId, profileId)
    return sessionReportSchema.parse(value)
  },
  async submitAttempt(input: SubmitAttemptInput) {
    const value = isTauri() ? await invoke('submit_attempt', { input }) : await browserService.submitAttempt(input)
    return attemptResultSchema.parse(value)
  },
  async overrideAttempt(attemptId: string, isCorrect: boolean) {
    const input = { attemptId, isCorrect }
    const value = isTauri() ? await invoke('override_attempt', { input }) : await browserService.overrideAttempt(input)
    return attemptResultSchema.parse(value)
  },
  async setProgressStatus(profileId: string, questionId: string, status: ProgressStatus) {
    const value = isTauri()
      ? await invoke('set_progress_status', { profileId, questionId, status })
      : await browserService.setProgressStatus(profileId, questionId, status)
    return progressSchema.parse(value)
  },

  async createImportJob(input: CreateImportJobInput) {
    const value = isTauri() ? await invoke('create_import_job', { input }) : await browserService.createImportJob(input)
    return importJobDtoSchema.parse(value)
  },
  async runImportPipeline(jobId: string) {
    const value = isTauri() ? await invoke('run_import_pipeline', { jobId }) : await browserService.runImportPipeline(jobId)
    return importJobDtoSchema.parse(value)
  },
  async getImportJob(jobId: string) {
    const value = isTauri() ? await invoke('get_import_job', { jobId }) : await browserService.getImportJob(jobId)
    return importJobDtoSchema.parse(value)
  },
  async listImportJobs(profileId: string) {
    const value = isTauri() ? await invoke('list_import_jobs', { profileId }) : await browserService.listImportJobs(profileId)
    return z.array(importJobDtoSchema).parse(value)
  },
  async updateCandidateDecisions(input: UpdateCandidateDecisionsInput) {
    const value = isTauri() ? await invoke('update_candidate_decisions', { input }) : await browserService.updateCandidateDecisions(input)
    return importJobDtoSchema.parse(value)
  },
  async commitImportJob(jobId: string) {
    const value = isTauri() ? await invoke('commit_import_job', { jobId }) : await browserService.commitImportJob(jobId)
    return importJobDtoSchema.parse(value)
  },
  async cancelImportJob(jobId: string) {
    const value = isTauri() ? await invoke('cancel_import_job', { jobId }) : await browserService.cancelImportJob(jobId)
    return importJobDtoSchema.parse(value)
  },

  // ── Chaoxing platform ──

  async getPlatformAccountStatus() {
    const value = isTauri()
      ? await invoke('get_platform_account_status')
      : await browserService.getPlatformAccountStatus()
    return platformAccountStatusSchema.parse(value)
  },
  async openChaoxingLogin() {
    if (isTauri()) await invoke<void>('open_chaoxing_login')
    else await browserService.openChaoxingLogin()
  },
  async completeChaoxingLogin() {
    const value = isTauri()
      ? await invoke('complete_chaoxing_login')
      : await browserService.completeChaoxingLogin()
    return platformAccountStatusSchema.parse(value)
  },
  async quickChaoxingLogin(phone: string, password: string) {
    const value = isTauri()
      ? await invoke('quick_chaoxing_login', { input: { phone, password } })
      : await browserService.quickChaoxingLogin(phone, password)
    return platformAccountStatusSchema.parse(value)
  },
  async discoverChaoxingAccount() {
    const value = isTauri()
      ? await invoke('discover_chaoxing_account')
      : await browserService.discoverChaoxingAccount()
    return platformAccountStatusSchema.parse(value)
  },
  async disconnectPlatformAccount() {
    const value = isTauri()
      ? await invoke('disconnect_platform_account')
      : await browserService.disconnectPlatformAccount()
    return platformAccountStatusSchema.parse(value)
  },
  async discoverChaoxingCourses() {
    const value = isTauri()
      ? await invoke('discover_chaoxing_courses')
      : await browserService.discoverChaoxingCourses()
    return z.array(remoteCourseSchema).parse(value)
  },
  async discoverChaoxingSelfTests(input: DiscoverSourcesInput) {
    const value = isTauri()
      ? await invoke('discover_chaoxing_self_tests', { input })
      : await browserService.discoverChaoxingSelfTests(input)
    return z.array(remoteSourceSchema).parse(value)
  },
  async discoverChaoxingAssignments(input: DiscoverSourcesInput) {
    const value = isTauri()
      ? await invoke('discover_chaoxing_assignments', { input })
      : await browserService.discoverChaoxingAssignments(input)
    return z.array(remoteSourceSchema).parse(value)
  },
}
