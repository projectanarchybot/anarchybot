import { readFile } from 'node:fs/promises'
import { expect } from '@playwright/test'
import { learning } from '../botSharing'
import { problemsOf } from '../problems'
import { begin, createAgent, enter, go, settled, test } from './server'

test('a bot goes into a file and comes back as another, and learns from an answer', async ({ page, server }) => {
  const problems = problemsOf(page)
  await enter(page, server)
  await createAgent(page, 'Nina')

  await page.getByRole('button', { name: 'Mais', exact: true }).click()
  await page.getByRole('button', { name: 'Baixar o arquivo' }).click()
  const download = page.waitForEvent('download')
  await page.getByRole('dialog').getByRole('button', { name: 'Baixar o arquivo' }).click()
  const file = await (await download).path()

  await go(page, '#/agentes/novo')
  await page.getByLabel('Tenho um arquivo').setInputFiles({ name: 'Nina.bot.json', mimeType: 'application/json', buffer: await readFile(file) })
  const dialog = page.getByRole('dialog')
  await expect(dialog.getByRole('heading', { name: 'Nina' })).toBeVisible()
  await dialog.getByRole('button', { name: 'Aceitar' }).click()
  await expect(page.getByRole('textbox', { name: 'Nome' })).toHaveValue('Nina 2')

  await begin(page, 'echo Conta conferida.')
  await settled(page, 2)
  await learning(page)
  await expect(dialog.getByRole('textbox', { name: 'Nome' })).toHaveValue('Conferir a conta de luz')
  await dialog.getByRole('button', { name: 'Aprender' }).click()
  await expect(dialog).toHaveCount(0)
  expect(problems).toEqual([])
})
