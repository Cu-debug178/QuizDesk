import { expect, test } from '@playwright/test'

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => localStorage.clear())
})

test('opens the subject home and enters Java', async ({ page }) => {
  await page.goto('/')

  await expect(page.getByRole('heading', { name: '选择今天要学习的学科' })).toBeVisible()
  const java = page.getByRole('button', { name: /Java.*374.*11.*1/s })
  await expect(java).toBeVisible()
  await java.click()

  await expect(page).toHaveURL(/#\/subjects\/subject-java/)
  await expect(page.getByRole('heading', { name: 'Java', exact: true })).toBeVisible()
  await expect(page.getByText('Java Web 原始题库')).toBeVisible()
})

test('starts a group from two selected sources', async ({ page }) => {
  await page.goto('/#/subjects/subject-java')
  const composerButton = page.getByRole('button', { name: /自定义组题/ })
  await expect(composerButton).toBeVisible()
  await page.keyboard.press('f')

  await expect(page.getByRole('heading', { name: '自定义组题' })).toBeFocused()
  await page.keyboard.press('Shift+Tab')
  await expect(page.getByRole('button', { name: /开始本组/ })).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(page.getByRole('dialog', { name: '自定义组题' })).toBeHidden()
  await expect(composerButton).toBeFocused()
  await composerButton.click()

  const drawer = page.getByRole('dialog', { name: '自定义组题' })
  await drawer.getByRole('button', { name: '清空来源' }).click()
  await drawer.getByRole('checkbox', { name: '线上测试1.pdf' }).check()
  await drawer.getByRole('checkbox', { name: '线上测试2.pdf' }).check()
  await expect(drawer.getByText('已选择 2 个来源')).toBeVisible()
  await drawer.getByRole('button', { name: /开始本组/ }).click()

  await expect(page).toHaveURL(/#\/quiz\//)
  await expect(page.getByText(/线上测试1\.pdf.*线上测试2\.pdf/s)).toBeVisible()
})
