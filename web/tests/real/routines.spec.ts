import { expect } from '@playwright/test'
import { problemsOf } from '../problems'
import { begin, createAgent, test, enter } from './server'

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

test('a routine keeps its three rules after a reload, and what a bot left is cancelled', async ({ page, server }) => {
  const problems = problemsOf(page)
  await enter(page, server)
  await createAgent(page, 'Nina')
  await page.evaluate(() => (location.hash = '#/rotinas/nova'))
  await page.getByRole('textbox', { name: 'Nome da rotina' }).fill('Avisos')
  await page.getByRole('textbox', { name: 'O que fazer' }).fill('echo Nada de novo.')
  await page.getByRole('switch', { name: /Só falar quando houver novidade/ }).check()
  await page.getByRole('combobox', { name: 'Conferir antes' }).selectOption({ label: 'Se um arquivo existe' })
  await page.getByRole('textbox', { name: 'Arquivo' }).fill('sinal.txt')
  await page.getByRole('combobox', { name: 'Até quando' }).selectOption({ label: 'Até um dia' })
  await page.getByLabel('Último dia').fill('2099-02-14')
  await page.getByRole('button', { name: 'Salvar' }).click()
  await expect(page.getByRole('button', { name: 'Fazer agora' })).toBeVisible()

  await page.reload()
  await expect(page.getByRole('switch', { name: /Só falar quando houver novidade/ })).toBeChecked()
  await expect(page.getByRole('combobox', { name: 'Conferir antes' })).toHaveValue('file_exists')
  await expect(page.getByRole('textbox', { name: 'Arquivo' })).toHaveValue('sinal.txt')
  await expect(page.getByLabel('Último dia')).toHaveValue('2099-02-14')

  const later = new Date(Date.now() + 3 * 86_400_000).toISOString().slice(0, 16)
  await begin(page, `tool come_back ${JSON.stringify({ at: later, note: 'Ver se o boleto chegou' })}`)
  await expect(page.locator('article').last()).toContainText('ok:')
  await page.evaluate(() => (location.hash = '#/rotinas'))
  const left = page.getByRole('region', { name: 'Os bots vão voltar nisto' })
  await expect(left.getByRole('listitem')).toContainText('Ver se o boleto chegou')
  await page.getByRole('button', { name: 'Cancelar Ver se o boleto chegou' }).click()
  await expect(left).toHaveCount(0)
  await page.reload()
  await expect(page.getByRole('link', { name: /Avisos/ })).toBeVisible()
  await expect(left).toHaveCount(0)
  expect(problems).toEqual([])
})
