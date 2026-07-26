import { expect, test } from '@playwright/test'

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => localStorage.clear())
})

test('completes the routed quiz workflow without mouse input', async ({ page }) => {
  const pageErrors: string[] = []
  page.on('pageerror', (error) => pageErrors.push(error.message))
  await page.goto('/')

  const java = page.getByRole('button', { name: /Java.*374.*11.*1/s })
  await java.focus()
  await page.keyboard.press('Enter')
  await expect(page).toHaveURL(/#\/subjects\/subject-java/)

  const composerButton = page.getByRole('button', { name: /自定义组题/ })
  await expect(composerButton).toBeVisible()
  await page.keyboard.press('f')
  const drawer = page.getByRole('dialog', { name: '自定义组题' })
  const drawCount = drawer.getByRole('spinbutton', { name: '题目数量' })
  await drawCount.focus()
  await page.keyboard.press('Control+A')
  await page.keyboard.type('2')
  const start = drawer.getByRole('button', { name: /开始本组/ })
  await start.focus()
  await page.keyboard.press('Enter')

  await expect(page).toHaveURL(/#\/quiz\//)
  await expect(page.getByText('1 / 2')).toBeVisible()
  await expect(page.getByRole('complementary', { name: '学习脉搏' })).toBeVisible()

  await page.keyboard.press('c')
  await expect(page.getByText('回答正确')).toBeVisible()
  await expect(page.getByText('2 / 2')).toBeVisible({ timeout: 2_000 })

  await page.keyboard.press('s')
  await expect(page.getByRole('complementary', { name: '学习脉搏' })).toBeHidden()
  await page.keyboard.press('s')
  await expect(page.getByRole('complementary', { name: '学习脉搏' })).toBeVisible()

  await page.keyboard.press('k')
  await expect(page.getByText('1 / 2')).toBeVisible()
  await page.keyboard.press('j')
  await expect(page.getByText('2 / 2')).toBeVisible()
  await page.keyboard.press('r')
  await expect(page.getByText('参考答案')).toBeVisible()
  await page.keyboard.press('c')
  await expect(page.getByText('回答正确')).toBeVisible()
  await page.keyboard.press('e')
  await expect(page.getByRole('button', { name: /错题/ })).toHaveAttribute('aria-pressed', 'true')
  await page.keyboard.press('Enter')

  await expect(page.getByText('本组已完成')).toBeVisible()
  expect(pageErrors).toEqual([])
})
