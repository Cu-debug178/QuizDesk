import { describe, expect, it } from 'vitest'
import tauriConfig from '../../src-tauri/tauri.conf.json'

interface TauriConfig {
  bundle?: {
    windows?: {
      wix?: {
        language?: string
      }
    }
  }
}

describe('Windows installer configuration', () => {
  it('uses an MSI locale that can encode the bundled Chinese source names', () => {
    const config = tauriConfig as TauriConfig

    expect(config.bundle?.windows?.wix?.language).toBe('zh-CN')
  })
})
