import { expect, test } from '@playwright/test'

test('what an agent writes never becomes HTML nor calls a stranger', async ({ page }) => {
  const outside: string[] = []
  page.on('request', (request) => {
    if (!request.url().startsWith('http://127.0.0.1:4173')) outside.push(request.url())
  })
  await page.goto('/?scene=hostile#/conversas')
  const answer = page.locator('.markdown').last()
  await expect(answer).toContainText('<img src=x onerror=')
  await expect(answer.locator('img, script, iframe')).toHaveCount(0)
  await expect(answer.getByRole('link')).toHaveCount(2)
  await expect(answer.getByRole('link', { name: 'pixel' })).toHaveAttribute('rel', 'noopener noreferrer')
  await expect(answer).toContainText('clique')
  expect(outside).toEqual([])
})
