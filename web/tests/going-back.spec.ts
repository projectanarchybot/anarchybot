/** The bin, going back to a copy and downloading one, as the drawing shows them. */

import { expect, test, type Locator, type Page } from '@playwright/test'
import { atCareHour } from './drawingDay'
import { photographed } from './photos'
import { problemsOf } from './problems'
import { card, dialog } from './regions'

async function backup(page: Page) {
  await atCareHour(page)
  await page.goto('/?scene=still#/configuracoes/backup')
  const found = card(page, 'Backup')
  await expect(found).toContainText('seguidos')
  await found.evaluate((element) => element.scrollIntoView({ block: 'end' }))
  return found
}

async function bin(page: Page) {
  await (await backup(page)).getByRole('button', { name: /^Lixeira/ }).click()
  const opened = dialog(page, 'Lixeira')
  await expect(opened).toContainText('Festa da escola')
  return opened
}

async function copies(page: Page) {
  await (await backup(page)).getByRole('button', { name: /^Voltar a uma cópia/ }).click()
  const opened = dialog(page, 'Voltar a uma cópia')
  await expect(firstCopy(opened)).toBeVisible()
  return opened
}

const firstCopy = (opened: Locator) => opened.getByRole('radio', { name: /^Cópia de/ }).first()

async function confirming(page: Page) {
  const choosing = await copies(page)
  await firstCopy(choosing).check()
  await choosing.getByRole('button', { name: 'Continuar' }).click()
  const asked = dialog(page, /^Voltar a .+\?$/)
  await expect(asked).toContainText('Saem 14 mensagens e 2 arquivos')
  return asked
}

async function download(page: Page) {
  await (await backup(page)).getByRole('button', { name: 'Baixar uma cópia' }).click()
  const opened = dialog(page, 'Baixar uma cópia')
  await expect(opened).toContainText('Se perder a senha, não há volta')
  return opened
}

async function removed(page: Page) {
  await page.goto('/?scene=still#/conversa/pix')
  await page.getByRole('button', { name: 'Mais opções' }).click()
  await page.getByRole('button', { name: 'Apagar conversa' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Apagar', exact: true }).click()
  await expect(page.getByRole('status').filter({ hasText: 'Conversa na lixeira' })).toBeVisible()
}

test('what was removed is in the bin, comes back, and goes for good only when confirmed', async ({ page }) => {
  const problems = problemsOf(page)
  const opened = await bin(page)
  await expect(opened).toContainText('Conversa, sai em 29 dias')
  await opened.getByRole('button', { name: 'Trazer de volta: Festa da escola' }).click()
  await expect(opened.getByRole('status')).toContainText('“Festa da escola” voltou.')
  await expect(opened.getByRole('listitem')).toHaveCount(2)
  await opened.getByRole('button', { name: 'Esvaziar' }).click()
  await page.getByRole('dialog').last().getByRole('button', { name: 'Esvaziar' }).click()
  await expect(opened.getByRole('listitem')).toHaveCount(0)
  expect(problems).toEqual([])
})

test('going back to a copy says what leaves before doing it', async ({ page }) => {
  const problems = problemsOf(page)
  const asked = await confirming(page)
  await expect(asked).toContainText('2 pessoas estão usando agora')
  await asked.getByRole('button', { name: 'Voltar', exact: true }).click()
  await expect(asked.getByRole('status')).toContainText('O programa vai recomeçar')
  expect(problems).toEqual([])
})

test('a copy is downloaded, locked unless the person says otherwise', async ({ page }) => {
  await page.route('**/own-copy/demo', (route) => route.fulfill({ body: 'x', headers: { 'content-disposition': 'attachment; filename="copia.anbcopy"' } }))
  const opened = await download(page)
  await expect(opened.getByLabel('Senha', { exact: true })).toBeVisible()
  await opened.getByRole('switch', { name: 'Trancar com senha' }).click()
  await expect(opened.getByLabel('Senha', { exact: true })).toHaveCount(0)
  const taken = page.waitForEvent('download')
  await opened.getByRole('button', { name: 'Baixar' }).click()
  await taken
})

photographed('the card with the two doors', 'f411-cartao', async (page) => {
  await backup(page)
})
photographed('the bin', 'f411-lixeira', async (page) => {
  await bin(page)
})
photographed('the notice after removing', 'f411-aviso', removed)
photographed('the copies to go back to', 'f553-voltar', async (page) => {
  await firstCopy(await copies(page)).check()
})
photographed('what going back leaves out', 'f553-antes', async (page) => {
  await confirming(page)
})
photographed('a locked copy to download', 'f551-baixar', async (page) => {
  await download(page)
})
