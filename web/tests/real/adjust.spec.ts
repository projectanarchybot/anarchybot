import { expect } from '@playwright/test'
import { problemsOf } from '../problems'
import { composer, say, test } from './server'

test('the main bot changes the theme of this browser when asked, and it is undone', async ({ page, server }) => {
  const problems = problemsOf(page)
  await page.goto(server.link)
  await page.getByRole('textbox', { name: 'Nome', exact: true }).fill('Lia')
  await page.getByRole('button', { name: 'Continuar' }).click()
  await page.getByRole('button', { name: 'Escolher depois' }).click()
  await page.getByRole('button', { name: 'Começar' }).click()
  await expect(composer(page)).toBeVisible()

  await say(page, 'tool settings_change {"what":"theme","to":"dark"}')

  const root = page.locator('html')
  await expect(root).toHaveAttribute('data-theme', 'dark')
  await page.getByRole('button', { name: 'Desfazer: Tema: escuro' }).click()
  await expect(root).not.toHaveAttribute('data-theme')
  await expect(page.getByText('Desfeito')).toBeVisible()
  expect(problems).toEqual([])
})
