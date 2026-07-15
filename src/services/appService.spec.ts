import { beforeEach, describe, expect, it, vi } from 'vitest'
import { appService } from './appService'
import { browserService } from './browserService'

beforeEach(() => {
  vi.restoreAllMocks()
  Reflect.deleteProperty(window, '__TAURI_INTERNALS__')
})

describe('app service facade', () => {
  it('adapts session position arguments to the command input', async () => {
    const setSessionPosition = vi.spyOn(browserService, 'setSessionPosition').mockResolvedValue()

    await appService.setSessionPosition('session-1', 'profile-1', 2)

    expect(setSessionPosition).toHaveBeenCalledWith({
      sessionId: 'session-1',
      profileId: 'profile-1',
      position: 2,
    })
  })
})
