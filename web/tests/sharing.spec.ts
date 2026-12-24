import { readFile } from 'node:fs/promises'
import { expect, test } from '@playwright/test'
import { problemsOf } from './problems'
import { bringingFolder, learning, receiving, takingAlong } from './botSharing'

test('what a bot did is learned after the person reads and changes it', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=still#/conversa/pix')
  await learning(page)
  const dialog = page.getByRole('dialog')
  await expect(dialog.getByRole('textbox', { name: 'Nome' })).toHaveValue('Conferir a conta de luz')
  await dialog.getByRole('button', { name: 'Mudar o texto' }).click()
  await dialog.getByRole('textbox', { name: 'Como fazer' }).fill('Entrar na página da luz\nGuardar o comprovante')
  await dialog.getByRole('button', { name: 'Aprender' }).click()
  await expect(dialog).toHaveCount(0)
  expect(problems).toEqual([])
})

test('a bot is downloaded with what the person lets go', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=still#/agentes/dora')
  await takingAlong(page)
  const dialog = page.getByRole('dialog')
  await expect(dialog.getByRole('checkbox', { name: /Nome, rosto e jeito de falar/ })).toBeDisabled()
  await dialog.getByRole('checkbox', { name: /Rotinas e automações/ }).uncheck()
  const download = page.waitForEvent('download')
  await dialog.getByRole('button', { name: 'Baixar o arquivo' }).click()
  const file = await download
  expect(file.suggestedFilename()).toBe('Dora.bot.json')
  expect(await readFile(await file.path(), 'utf8')).toContain('anarchyBots')
  await expect(dialog).toHaveCount(0)
  expect(problems).toEqual([])
})

test('the whole team is taken in one file, without those left out', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=still#/agentes/dora')
  await page.getByRole('button', { name: 'Mais', exact: true }).click()
  await page.getByRole('button', { name: 'Mandar o time' }).click()
  const dialog = page.getByRole('dialog', { name: 'Quem vai no arquivo?' })
  const bots = dialog.getByRole('checkbox')
  // A count does not wait for the list, which comes after the window.
  await expect(bots.first()).toBeVisible()
  const all = await bots.count()
  expect(all).toBeGreaterThan(1)
  // All go at first.
  for (const bot of await bots.all()) await expect(bot).toBeChecked()
  await bots.first().uncheck()
  const left = all - 1
  const download = page.waitForEvent('download')
  await dialog.getByRole('button', { name: left === 1 ? 'Baixar 1 bot' : `Baixar ${left} bots` }).click()
  expect((await download).suggestedFilename()).toBe('time.bot.json')
  await expect(dialog).toHaveCount(0)
  expect(problems).toEqual([])
})

test('a copy takes a number and is opened', async ({ page }) => {
  await page.goto('/?scene=still#/agentes/dora')
  await takingAlong(page)
  await page.getByRole('dialog').getByRole('button', { name: 'Duplicar' }).click()
  await expect(page.getByRole('textbox', { name: 'Nome' })).toHaveValue('Dora 2')
})

test('what comes in a file is read before it is accepted', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=still#/agentes/novo')
  await receiving(page)
  const dialog = page.getByRole('dialog')
  await expect(dialog).toContainText('Não traz permissão nenhuma.')
  await dialog.getByRole('button', { name: 'Ler' }).click()
  await expect(dialog.getByText('Fala com calma e mostra um exemplo antes de explicar.')).toBeVisible()
  await dialog.getByRole('button', { name: 'Ver' }).click()
  await expect(dialog.getByText('Olhar as telas novas')).toBeVisible()
  await dialog.getByRole('button', { name: 'Aceitar' }).click()
  await expect(page.getByRole('textbox', { name: 'Nome' })).toHaveValue('Dora 2')
  expect(problems).toEqual([])
})

test('a file of a newer version is told and nothing is accepted', async ({ page }) => {
  await page.goto('/?scene=still#/agentes/novo')
  await page.getByLabel('Tenho um arquivo').setInputFiles({ name: 'novo.bot.json', mimeType: 'application/json', buffer: Buffer.from('{"anarchyBots":2}') })
  const dialog = page.getByRole('dialog')
  await expect(dialog).toContainText('versão mais nova')
  await expect(dialog.getByRole('button', { name: 'Aceitar' })).toHaveCount(0)
})

test('from another program, what to bring is chosen and then read', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=still#/agentes/novo')
  await bringingFolder(page)
  const dialog = page.getByRole('dialog')
  await expect(dialog.getByRole('checkbox', { name: /38 lembranças/ })).not.toBeChecked()
  await dialog.getByRole('checkbox', { name: /Revisor de textos/ }).uncheck()
  await dialog.getByRole('button', { name: 'Trazer 1' }).click()
  await dialog.getByRole('button', { name: 'Aceitar' }).click()
  await expect(page.getByRole('textbox', { name: 'Nome' })).toHaveValue('Ajudante da casa')
  expect(problems).toEqual([])
})
