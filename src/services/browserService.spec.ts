import { beforeEach, describe, expect, it, vi } from 'vitest'
import { bootstrapSchema } from '../types/app'

async function freshService() {
  vi.resetModules()
  return (await import('./browserService')).browserService
}

beforeEach(() => {
  localStorage.clear()
})

describe('browser service parity', () => {
  it('returns the complete parsed bootstrap contract', async () => {
    const service = await freshService()
    const bootstrap = bootstrapSchema.parse(await service.bootstrap())

    expect(bootstrap.subjects.map(({ id }) => id)).toEqual(['subject-java'])
    expect(bootstrap.banks[0]?.subjectId).toBe('subject-java')
    expect(bootstrap.sources).toHaveLength(11)
    expect(bootstrap.questions).toHaveLength(374)
    expect(bootstrap.questions.every(({ sourceFileIds }) => sourceFileIds.length > 0)).toBe(true)
  })

  it('persists preferences independently for each profile', async () => {
    const service = await freshService()
    const first = await service.bootstrap()
    const second = await service.createProfile('第二档案')
    await service.savePreferences({
      profileId: second.id,
      preferences: { ...first.preferences, statsVisible: false, statsRatio: 0.3 },
    })

    expect((await service.bootstrap()).preferences.statsVisible).toBe(false)
    const restoredFirst = await service.activateProfile(first.activeProfileId)
    expect(restoredFirst.preferences.statsVisible).toBe(true)
    expect(restoredFirst.preferences.statsRatio).toBe(0.22)
  })

  it('persists active session option order and position', async () => {
    const service = await freshService()
    const bootstrap = await service.bootstrap()
    const question = bootstrap.questions.find(({ options }) => options.length >= 4)!
    const optionOrder = question.options.map(({ key }) => key).reverse()
    const session = await service.startSession({
      profileId: bootstrap.activeProfileId,
      bankId: question.bankId,
      mode: 'quiz',
      replaceActive: false,
      questions: [{ questionId: question.id, optionOrder }],
    })
    await service.setSessionPosition({
      sessionId: session.id,
      profileId: bootstrap.activeProfileId,
      position: 0,
    })

    const restored = await service.bootstrap()
    expect(restored.activeSession?.questions[0]?.optionOrder).toEqual(optionOrder)
    expect(restored.activeSession?.currentPosition).toBe(0)
  })

  it('rejects an invalid option permutation', async () => {
    const service = await freshService()
    const bootstrap = await service.bootstrap()
    const question = bootstrap.questions.find(({ options }) => options.length >= 4)!

    await expect(service.startSession({
      profileId: bootstrap.activeProfileId,
      bankId: question.bankId,
      mode: 'quiz',
      replaceActive: false,
      questions: [{ questionId: question.id, optionOrder: ['A', 'A', 'FOREIGN'] }],
    })).rejects.toThrow('选项显示顺序无效')
  })

  it('drops a structurally invalid cached active session', async () => {
    localStorage.setItem('quizdesk-browser-preview-v2', JSON.stringify({
      profiles: [{ id: 'profile-default', name: '默认档案', isActive: true }],
      activeProfileId: 'profile-default',
      progress: {},
      preferences: {},
      activeSessions: { 'profile-default': { id: 42, questions: 'broken' } },
      attempts: {},
    }))
    const service = await freshService()

    expect((await service.bootstrap()).activeSession).toBeNull()
  })

  it('normalizes progress from a cache created before review timestamps', async () => {
    let service = await freshService()
    const questionId = (await service.bootstrap()).questions[0]!.id
    localStorage.setItem('quizdesk-browser-preview-v2', JSON.stringify({
      profiles: [{ id: 'profile-default', name: '默认档案', isActive: true }],
      activeProfileId: 'profile-default',
      progress: {
        [`profile-default:${questionId}`]: {
          attempts: 1,
          correct: 1,
          wrong: 0,
          consecutiveCorrect: 1,
          status: 'new',
        },
      },
      preferences: {},
      activeSessions: {},
      attempts: {},
    }))
    service = await freshService()

    const progress = await service.setProgressStatus('profile-default', questionId, 'mastered')

    expect(progress.lastReviewedAt).toBeNull()
  })

  it('submitAttempt rejects a mismatched profile id', async () => {
    const service = await freshService()
    const bootstrap = await service.bootstrap()
    const question = bootstrap.questions.find(({ options }) => options.length >= 4)!
    const session = await service.startSession({
      profileId: bootstrap.activeProfileId,
      bankId: question.bankId,
      mode: 'quiz',
      replaceActive: false,
      questions: [{ questionId: question.id, optionOrder: question.options.map(({ key }) => key) }],
    })

    await expect(service.submitAttempt({
      sessionId: session.id,
      profileId: 'wrong-profile',
      questionId: question.id,
      userAnswer: 'A',
      elapsedMs: 0,
    })).rejects.toThrow('场次不属于当前学习档案')
  })

  it('finishSession rejects a mismatched profile id', async () => {
    const service = await freshService()
    const bootstrap = await service.bootstrap()
    const question = bootstrap.questions.find(({ options }) => options.length >= 4)!
    const session = await service.startSession({
      profileId: bootstrap.activeProfileId,
      bankId: question.bankId,
      mode: 'quiz',
      replaceActive: false,
      questions: [{ questionId: question.id, optionOrder: question.options.map(({ key }) => key) }],
    })

    await expect(service.finishSession(session.id, 'wrong-profile')).rejects.toThrow('场次不属于当前学习档案')
  })

  it('overrideAttempt rejects when the attempt profile does not own the session', async () => {
    const service = await freshService()
    const bootstrap = await service.bootstrap()
    const question = bootstrap.questions.find(({ options }) => options.length >= 4)!
    const session = await service.startSession({
      profileId: bootstrap.activeProfileId,
      bankId: question.bankId,
      mode: 'quiz',
      replaceActive: false,
      questions: [{ questionId: question.id, optionOrder: question.options.map(({ key }) => key) }],
    })
    const result = await service.submitAttempt({
      sessionId: session.id,
      profileId: bootstrap.activeProfileId,
      questionId: question.id,
      userAnswer: 'A',
      elapsedMs: 0,
    })

    // Tamper with the stored attempt so its profileId no longer matches the session owner
    const stored = JSON.parse(localStorage.getItem('quizdesk-browser-preview-v2')!)
    const attemptEntry = Object.entries(stored.attempts as Record<string, unknown>).find(
      ([, a]: [string, unknown]) => (a as { result: { attemptId: string } }).result.attemptId === result.attemptId,
    )!
    ;(attemptEntry[1] as { input: { profileId: string } }).input.profileId = 'wrong-profile'
    localStorage.setItem('quizdesk-browser-preview-v2', JSON.stringify(stored))

    const fresh = await freshService()
    await expect(fresh.overrideAttempt({ attemptId: result.attemptId, isCorrect: true })).rejects.toThrow(
      '场次不属于当前学习档案',
    )
  })
})
