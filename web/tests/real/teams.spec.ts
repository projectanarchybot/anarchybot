/** A ready team made on the real server. */
import { expect } from '@playwright/test'
import { problemsOf } from '../problems'
import { enter, go, press, test } from './server'

test('a ready team is made with its group and its panel, and is still there after a reload', async ({ page, server }) => {
  const problems = problemsOf(page)
  await enter(page, server)
  await go(page, '#/equipe')
  await page.getByRole('button', { name: /^Loja na internet/ }).click()
  await press(page, 'Montar equipe com 4 bots')
  const greeting = page.getByText('A equipe Loja na internet está pronta. O que fazemos primeiro?', { exact: true })
  await expect(greeting).toBeVisible()

  await page.getByRole('radio', { name: 'Painel' }).check()
  await expect(page.getByText('Vendas de hoje')).toBeVisible()
  await expect(page.getByRole('link', { name: /Ivo, atendimento/ })).toBeVisible()
  await page.reload()
  await expect(page.getByText('Vendas de hoje')).toBeVisible()
  await page.getByRole('radio', { name: 'Conversa' }).check()
  await expect(greeting).toBeVisible()
  expect(problems).toEqual([])
})
