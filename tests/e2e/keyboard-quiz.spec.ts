import { expect, test } from '@playwright/test'

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => localStorage.clear())
  await page.goto('/')
  await expect(page.getByText('Java Web 原始题库').first()).toBeVisible()
})

test('completes core quiz actions without mouse input', async ({ page }) => {
  await expect(page.getByText('374 题')).toBeVisible()
  await expect(page.getByText('1 / 20')).toBeVisible()

  await page.keyboard.press('c')
  await expect(page.getByText('回答正确')).toBeVisible()
  await expect(page.getByText('2 / 20')).toBeVisible({ timeout: 2_000 })

  await page.keyboard.press('Control+k')
  await expect(page.getByRole('dialog', { name: '命令面板' })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(page.getByRole('dialog', { name: '命令面板' })).toBeHidden()

  await page.keyboard.press('/')
  await page.keyboard.type('JavaScript 中主要包括两种注释')
  await page.keyboard.press('Enter')
  await expect(page.getByText('1 / 1')).toBeVisible()
  await expect(page.getByText('缺少官方答案')).toBeVisible()

  await page.keyboard.type('多行')
  await page.keyboard.press('Enter')
  await expect(page.getByText('请手动判断')).toBeVisible()
  await page.keyboard.press('Escape')
  await page.keyboard.press('c')
  await expect(page.getByText('回答正确')).toBeVisible()
  await expect(page.locator('.stat-grid dd').first()).toHaveText('2')
  await page.keyboard.press('Enter')
  await expect(page.getByText('本组已完成')).toBeVisible()
  await expect(page.getByText('100% 正确率')).toBeVisible()
})
