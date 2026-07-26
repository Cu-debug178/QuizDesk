import { mount } from '@vue/test-utils'
import { afterEach, describe, expect, it } from 'vitest'
import ShortcutRecorder from './ShortcutRecorder.vue'

const wrappers: ReturnType<typeof mount>[] = []

afterEach(() => {
  for (const wrapper of wrappers) wrapper.unmount()
  wrappers.length = 0
  document.body.replaceChildren()
})

function render(open = true) {
  const wrapper = mount(ShortcutRecorder, {
    props: { open, actionName: '下一题' },
    attachTo: document.body,
  })
  wrappers.push(wrapper)
  return wrapper
}

describe('ShortcutRecorder', () => {
  it('records a normalized chord', async () => {
    const wrapper = render()

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'J', shiftKey: true }))
    await wrapper.vm.$nextTick()

    expect(wrapper.emitted('record')).toEqual([['Shift+J']])
  })

  it('ignores IME composition events', async () => {
    const wrapper = render()

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', isComposing: true }))
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', keyCode: 229 }))
    await wrapper.vm.$nextTick()

    expect(wrapper.emitted('record')).toBeUndefined()
  })

  it('captures only the first normalized chord', async () => {
    const wrapper = render()

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'j' }))
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'k' }))
    await wrapper.vm.$nextTick()

    expect(wrapper.emitted('record')).toEqual([['J']])
  })

  it('does not record an operating-system reserved chord', async () => {
    const wrapper = render()

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'F4', altKey: true }))
    await wrapper.vm.$nextTick()

    expect(wrapper.emitted('record')).toBeUndefined()
    expect(wrapper.get('[role="alert"]').text()).toContain('系统保留')
  })

  it('cancels on Escape', async () => {
    const wrapper = render()

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))
    await wrapper.vm.$nextTick()

    expect(wrapper.emitted('cancel')).toHaveLength(1)
    expect(wrapper.emitted('record')).toBeUndefined()
  })

  it('moves focus into the dialog and restores the trigger after closing', async () => {
    const trigger = document.createElement('button')
    document.body.append(trigger)
    trigger.focus()
    const wrapper = render(false)

    await wrapper.setProps({ open: true })
    await wrapper.vm.$nextTick()

    expect(document.activeElement).toBe(wrapper.get('[role="dialog"]').element)

    await wrapper.setProps({ open: false })
    await wrapper.vm.$nextTick()

    expect(document.activeElement).toBe(trigger)
  })

  it('redirects programmatic focus back into the open dialog', async () => {
    const outside = document.createElement('button')
    document.body.append(outside)
    const wrapper = render()
    await wrapper.vm.$nextTick()

    outside.focus()
    await wrapper.vm.$nextTick()

    expect(document.activeElement).toBe(wrapper.get('[role="dialog"]').element)
  })
})
