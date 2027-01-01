import { expect, type Page } from '@playwright/test'
import { readFile } from 'node:fs/promises'
import { join } from 'node:path'
import { askApart, inMenu, nameButton, openModels } from '../conversationMenu'
import { problemsOf } from '../problems'
import { makeTable } from '../tables'
import { chooseIn } from '../talk'
import { begin, createAgent, enter, press, settled, test, type RealServer } from './server'

const answers = (page: Page) => page.locator('article')

/** A conversation with Nina alone, once its first answer is whole. */
async function talking(page: Page, server: RealServer) {
  await enter(page, server)
  await createAgent(page, 'Nina')
  await begin(page, 'echo Marquei o dentista para quinta')
  await settled(page, 2)
}

test('the model is changed from the conversation, a message is pinned and a question stays apart', async ({ page, server }) => {
  const problems = problemsOf(page)
  await talking(page, server)

  const models = await openModels(page)
  await models.getByRole('radio', { name: /^haiku/i }).check()
  await expect(page.getByText('Nina agora usa')).toBeVisible()
  await page.keyboard.press('Escape')
  await page.keyboard.press('Escape')

  await chooseIn(page, answers(page).nth(1), 'Fixar')
  await inMenu(page, /^Mensagens fixadas/)
  await expect(page.getByRole('main').getByRole('listitem')).toContainText('Marquei o dentista para quinta')
  await page.getByRole('link', { name: 'Ver na conversa' }).click()
  await expect(answers(page)).toHaveCount(2)

  const aside = await askApart(page, 'e o convênio?')
  await expect(aside.getByRole('button', { name: 'Incluir na conversa' })).toBeVisible()
  await expect(answers(page)).toHaveCount(2)
  await aside.getByRole('button', { name: 'Incluir na conversa' }).click()
  await page.keyboard.press('Escape')
  await expect(answers(page)).toHaveCount(4)
  expect(problems).toEqual([])
})

test('the details keep the folders, and a table is made, filled and downloaded', async ({ page, server }) => {
  await talking(page, server)
  await nameButton(page).click()
  await press(page, 'Detalhes de Nina')

  await page.getByRole('button', { name: /^Pastas/ }).click()
  const folders = page.getByRole('dialog', { name: 'Pastas que o bot vê' })
  const path = folders.getByRole('combobox', { name: 'Caminho da pasta' })
  await path.fill(join(server.home, 'nada'))
  await folders.getByRole('button', { name: 'Salvar' }).click()
  await expect(folders.getByRole('alert')).toContainText('A pasta não existe')
  await folders.getByRole('button', { name: /^Remover / }).click()
  await path.fill(join(server.home, 'loja'))
  await folders.getByRole('button', { name: 'Salvar' }).click()
  await expect(page.getByRole('button', { name: 'Pastas Só loja' })).toBeVisible()

  await page.getByRole('link', { name: /^Tabelas/ }).click()
  await makeTable(page, 'Vacinas', 'Vacina')
  await press(page, 'Adicionar linha')
  const row = page.getByRole('dialog', { name: 'Nova linha' })
  await row.getByRole('textbox', { name: 'Vacina' }).fill('=SOMA(A1) “gripe” ç')
  await row.getByRole('button', { name: 'Salvar' }).click()
  await expect(page.getByRole('cell', { name: '=SOMA(A1) “gripe” ç' })).toBeVisible()

  await press(page, 'Mais opções')
  const downloading = page.waitForEvent('download')
  await press(page, 'Baixar CSV')
  const text = await readFile((await (await downloading).path())!, 'utf8')
  expect(text).toContain("'=SOMA(A1) “gripe” ç")
})
