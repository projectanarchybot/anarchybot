import { expect } from '@playwright/test'
import { problemsOf } from '../problems'
import { createAgent, enter, test } from './server'

test('a routine is run by hand and by a call to its address', async ({ page, server }) => {
  const problems = problemsOf(page)
  await enter(page, server)
  await createAgent(page, 'Nina')
  await page.evaluate(() => (location.hash = '#/rotinas/nova'))
  await page.getByRole('textbox', { name: 'Nome da rotina' }).fill('Avisos')
  await page.getByRole('textbox', { name: 'O que fazer' }).fill('echo Nada de novo.')
  await page.getByRole('radio', { name: 'Endereço' }).check()
  await page.getByRole('button', { name: 'Salvar' }).click()
  await expect(page.getByText('Copie agora')).toBeVisible()
  const shown = await page.locator('code').allTextContents()
  const [url = '', secret = ''] = shown

  const answered = await page.request.post(url, { headers: { authorization: `Bearer ${secret}` }, data: 'do lado de fora' })
  expect(answered.status()).toBe(202)
  const wrong = await page.request.post(url, { headers: { authorization: 'Bearer outro' }, data: 'do lado de fora' })
  expect(wrong.status()).toBe(401)

  const run = page.getByRole('link', { name: /Hoje, / })
  await expect(run).toHaveCount(1)
  await run.click()
  await expect(page.getByText('Rotina Avisos').first()).toBeVisible()
  await expect(page.locator('article').last()).toContainText('Nada de novo.')
  expect(problems.filter((problem) => !problem.includes('401'))).toEqual([])
})
