import { invoke } from '@tauri-apps/api/core'
import { attemptResultSchema, bootstrapSchema, profileSchema, progressSchema, sessionReportSchema } from '../types/app'
import type { ProgressStatus, StartSessionInput, SubmitAttemptInput } from '../types/app'
import { browserService } from './browserService'

const isTauri = () => '__TAURI_INTERNALS__' in window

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
    return isTauri()
      ? await invoke<{ id: string; questionCount: number }>('start_session', { input })
      : await browserService.startSession(input)
  },
  async finishSession(sessionId: string) {
    const input = { sessionId }
    const value = isTauri()
      ? await invoke('finish_session', { input })
      : await browserService.finishSession(sessionId)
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
}
