import { expect, test } from '@playwright/test'

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => {
    localStorage.clear()
    Math.random = () => 0
  })
})

test('keeps option labels, shuffle defaults, and shortcuts isolated by profile', async ({ page }) => {
  const pageErrors: string[] = []
  page.on('pageerror', (error) => pageErrors.push(error.message))

  await page.goto('/#/settings/shortcuts')
  await expect(page.getByRole('heading', { name: '快捷键与选项' })).toBeVisible()

  await page.getByRole('textbox', { name: '位置 1 标记' }).fill('Q')
  await page.getByRole('checkbox', { name: '默认随机选项顺序' }).check()

  const firstOptionAction = page.getByRole('group', { name: '选择选项位置 1' })
  await firstOptionAction.getByRole('button', { name: '添加快捷键' }).click()
  await expect(page.getByRole('dialog', { name: '录制快捷键' })).toBeVisible()
  await page.keyboard.press('q')
  await expect(firstOptionAction.getByText('Q', { exact: true })).toBeVisible()

  const revealAction = page.getByRole('group', { name: '查看答案' })
  await revealAction.getByRole('button', { name: '删除 查看答案 快捷键 R' }).click()
  await revealAction.getByRole('button', { name: '添加快捷键' }).click()
  await page.keyboard.press('v')
  await expect(revealAction.getByText('V', { exact: true })).toBeVisible()

  await page.getByRole('button', { name: '保存设置' }).click()
  await expect(page.getByRole('status')).toHaveText('设置已保存')

  await page.goto('/#/subjects/subject-java')
  await page.getByRole('button', { name: /自定义组题/ }).click()
  const composer = page.getByRole('dialog', { name: '自定义组题' })
  await expect(composer.getByRole('checkbox', { name: '随机选项顺序' })).toBeChecked()
  await composer.getByRole('spinbutton', { name: '题目数量' }).fill('2')
  await composer.getByRole('button', { name: /开始本组/ }).click()

  await expect(page).toHaveURL(/#\/quiz\//)
  const firstDisplayedOption = page.getByRole('button', { name: /^Q\s/ }).first()
  await expect(firstDisplayedOption).toBeVisible()
  await page.keyboard.press('q')
  await expect(firstDisplayedOption).toHaveAttribute('aria-pressed', 'true')

  await page.keyboard.press('j')
  await expect(page.getByText('2 / 2')).toBeVisible()
  await expect(page.getByRole('button', { name: /查看答案 V/ })).toBeVisible()
  await page.keyboard.press('v')
  await expect(page.getByText('参考答案')).toBeVisible()

  page.once('dialog', (dialog) => dialog.accept('第二档案'))
  await page.getByRole('button', { name: '新建学习档案' }).click()
  await expect(page.getByRole('combobox', { name: '学习档案' })).toHaveValue(/.+/)
  await page.goto('/#/settings/shortcuts')

  await expect(page.getByRole('textbox', { name: '位置 1 标记' })).toHaveValue('A')
  await expect(page.getByRole('checkbox', { name: '默认随机选项顺序' })).not.toBeChecked()
  await expect(page.getByRole('group', { name: '选择选项位置 1' }).getByText('Q', { exact: true })).toHaveCount(0)
  await expect(page.getByRole('group', { name: '查看答案' }).getByText('V', { exact: true })).toHaveCount(0)

  await page.getByRole('combobox', { name: '学习档案' }).selectOption({ label: '默认档案' })
  await expect(page.getByRole('textbox', { name: '位置 1 标记' })).toHaveValue('Q')
  await expect(page.getByRole('checkbox', { name: '默认随机选项顺序' })).toBeChecked()
  await expect(page.getByRole('group', { name: '选择选项位置 1' }).getByText('Q', { exact: true })).toBeVisible()
  await expect(page.getByRole('group', { name: '查看答案' }).getByText('V', { exact: true })).toBeVisible()
  expect(pageErrors).toEqual([])
})
