import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { appService } from '../services/appService'
import { usePreferencesStore } from '../stores/preferences'
import type { ProfilePreferences } from '../types/app'
import ShortcutSettingsView from './ShortcutSettingsView.vue'

const wrappers: ReturnType<typeof mount>[] = []

const defaults = (): ProfilePreferences => ({
  statsVisible: true,
  statsRatio: 0.22,
  shuffleOptions: false,
  optionLabels: ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I'],
  keyBindings: {},
})

afterEach(() => {
  for (const wrapper of wrappers) wrapper.unmount()
  wrappers.length = 0
  document.body.replaceChildren()
  vi.restoreAllMocks()
})

function render(preferences: ProfilePreferences = defaults()) {
  const pinia = createPinia()
  setActivePinia(pinia)
  const store = usePreferencesStore()
  store.hydrate('profile-default', preferences)
  const savePreferences = vi.spyOn(appService, 'savePreferences')
    .mockImplementation(async ({ preferences: saved }) => saved)
  const wrapper = mount(ShortcutSettingsView, {
    attachTo: document.body,
    global: { plugins: [pinia] },
  })
  wrappers.push(wrapper)
  return { wrapper, store, savePreferences }
}

function buttonNamed(wrapper: ReturnType<typeof mount>, name: string) {
  const button = wrapper.findAll('button').find((candidate) => candidate.text().includes(name))
  if (!button) throw new Error(`找不到按钮：${name}`)
  return button
}

async function save(wrapper: ReturnType<typeof mount>) {
  await buttonNamed(wrapper, '保存设置').trigger('click')
  await flushPromises()
}

describe('ShortcutSettingsView', () => {
  it('persists no key-binding overrides for a label-only edit', async () => {
    const { wrapper, savePreferences } = render()

    await wrapper.get('input[aria-label="位置 1 标记"]').setValue('Q')
    await save(wrapper)

    expect(savePreferences).toHaveBeenCalledOnce()
    const saved = savePreferences.mock.calls[0]![0].preferences
    expect(saved.optionLabels[0]).toBe('Q')
    expect(saved.keyBindings).toEqual({})
  })

  it('persists no key-binding overrides after confirmed restore', async () => {
    vi.spyOn(window, 'confirm').mockReturnValue(true)
    const custom: ProfilePreferences = {
      ...defaults(),
      shuffleOptions: true,
      optionLabels: ['Q', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I'],
      keyBindings: { 'quiz.reveal': ['V'] },
    }
    const { wrapper, savePreferences } = render(custom)

    await buttonNamed(wrapper, '恢复默认').trigger('click')
    await save(wrapper)

    const saved = savePreferences.mock.calls[0]![0].preferences
    expect(saved.optionLabels).toEqual(defaults().optionLabels)
    expect(saved.shuffleOptions).toBe(false)
    expect(saved.keyBindings).toEqual({})
  })

  it('retains a genuinely changed binding as an ordered override', async () => {
    const { wrapper, savePreferences } = render()
    const revealAction = wrapper.get('[role="group"][aria-label="查看答案"]')

    await revealAction.get('button[aria-label="删除 查看答案 快捷键 R"]').trigger('click')
    await revealAction.get('button[aria-label="添加快捷键"]').trigger('click')
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'v' }))
    await flushPromises()
    await save(wrapper)

    expect(savePreferences.mock.calls[0]![0].preferences.keyBindings).toEqual({
      'quiz.reveal': ['V'],
    })
  })

  it('disables save and renders an error for duplicate labels', async () => {
    const { wrapper } = render()

    await wrapper.get('input[aria-label="位置 2 标记"]').setValue('A')

    expect(buttonNamed(wrapper, '保存设置').attributes('disabled')).toBeDefined()
    expect(wrapper.text()).toContain('选项标记忽略大小写后不能重复')
  })
})
