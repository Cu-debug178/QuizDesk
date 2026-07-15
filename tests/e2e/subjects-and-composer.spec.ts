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
