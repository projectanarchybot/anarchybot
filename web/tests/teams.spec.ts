/** Ready teams and their panel, over the imitated server. */
import AxeBuilder from '@axe-core/playwright'
import { expect, test, type Page } from '@playwright/test'
import { atDrawingHour } from './drawingDay'
import { addButton } from './organize'
import { problemsOf } from './problems'

const clean = async (page: Page) => expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([])

async function open(page: Page, address: string): Promise<void> {
  await atDrawingHour(page)
  await page.goto(address)
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
}

test('a ready team shows its bots before any is made, and what is taken out is not made', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, '/?scene=nobody#/equipe')
  // Nothing is chosen for the person.
  await expect(page.getByRole('button', { name: /^Montar equipe/ })).toHaveCount(0)

  await page.getByRole('button', { name: /^Loja na internet/ }).click()
  await expect(page.getByRole('switch', { name: 'Lia' })).toBeChecked()
  await expect(page.getByRole('switch', { name: 'Rui' })).not.toBeChecked()
  await page.getByRole('switch', { name: 'Tobias' }).uncheck()
  await page.getByRole('button', { name: /Ivo, atendimento/ }).click()
  const bot = page.getByRole('dialog', { name: 'Mudar Ivo' })
  await bot.getByRole('textbox', { name: 'Nome' }).fill('Bento')
  await bot.getByRole('button', { name: 'Pronto' }).click()
  await clean(page)

  await page.getByRole('button', { name: 'Montar equipe com 3 bots' }).click()
  await expect(page.getByText('A equipe Loja na internet está pronta. O que fazemos primeiro?', { exact: true })).toBeVisible()
  await page.getByRole('radio', { name: 'Painel' }).check()
  await expect(page.getByText('Vendas de hoje')).toBeVisible()
  await expect(page.getByRole('link', { name: /Bento, atendimento/ })).toBeVisible()
  await expect(page.getByRole('main').getByRole('link', { name: /Tobias/ })).toHaveCount(0)
  expect(problems).toEqual([])
})

test('a team starts from the button that adds under the groups', async ({ page }) => {
  await open(page, '/?scene=still#/conversas')
  await addButton(page).click()
  await page.getByRole('button', { name: 'Nova equipe' }).click()
  await expect(page).toHaveURL(/#\/equipe$/)
  await expect(page.getByRole('heading', { name: 'O que você vai coordenar?' })).toBeVisible()
})

test('the panel tells what is unusual, what comes and who looks after it', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, '/?scene=teams#/equipe/faculdade')
  await expect(page.getByText('Visto agora por Lia')).toBeVisible()
  await expect(page.getByText('Um vence amanhã')).toBeVisible()
  await expect(page.getByRole('heading', { name: 'O trabalho de História está parado há 5 dias' })).toBeVisible()
  await expect(page.getByRole('listitem').filter({ hasText: 'Prova de Cálculo' })).toContainText('Sex 25')
  await expect(page.getByRole('listitem').filter({ hasText: 'Cálculo' }).filter({ hasText: '5 de 8' })).toBeVisible()
  await expect(page.getByRole('link', { name: /Nina, prazos/ })).toContainText('Revisou a semana')
  await expect(page.getByRole('link', { name: /Ivo, trabalhos/ })).toContainText('Montando o relatório')
  await clean(page)

  await page.getByRole('button', { name: 'Escolher o tema' }).click()
  await expect(page).toHaveURL(/#\/conversa\/faculdade$/)
  await expect(page.locator('article').filter({ hasText: 'Quero escolher o tema' })).toBeVisible()
  expect(problems).toEqual([])
})

test('how far a bot decides, chosen on it, is said in the panel of its team', async ({ page }) => {
  await open(page, '/?scene=teams#/agentes/ivo')
  await page.getByRole('radiogroup', { name: 'E-mail' }).getByRole('radio', { name: 'Só olha' }).check()
  await page.evaluate(() => (location.hash = '#/equipe/faculdade'))
  await expect(page.getByRole('link', { name: /Ivo, trabalhos/ })).toContainText('E-mail: Só olha')
  await expect(page.getByText('Pagar é sempre com você. Nenhum bot paga.')).toBeVisible()
})

test('who takes care of the program calls a person into a group, by a link', async ({ page }) => {
  await open(page, '/?scene=teams#/conversa/faculdade')
  await page.getByRole('button', { name: 'Mais opções' }).click()
  await page.getByRole('button', { name: 'Convidar uma pessoa' }).click()
  const dialog = page.getByRole('dialog', { name: 'Convidar uma pessoa' })
  await dialog.getByRole('textbox', { name: 'Nome ou e-mail' }).fill('Bia')
  await dialog.getByRole('button', { name: 'Criar link' }).click()
  await expect(dialog.getByText('#invite=')).toBeVisible()
  await clean(page)
  await dialog.getByRole('button', { name: 'Pronto' }).click()
  await expect(dialog).toHaveCount(0)
})

test('someone from outside has the group they were invited to, and nothing around it', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, '/?scene=guest#/configuracoes')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Faculdade')
  await expect(page.getByRole('navigation')).toHaveCount(0)
  await expect(page.getByRole('button', { name: /Mais opções|Voltar|Reunir/ })).toHaveCount(0)
  await page.getByRole('textbox', { name: 'Peça, anote ou pergunte' }).fill('Posso ajudar no tema?')
  await page.keyboard.press('Enter')
  await expect(page.locator('article').filter({ hasText: 'Posso ajudar no tema?' })).toBeVisible()
  await clean(page)
  // With no Configurações, their own account is erased from the group.
  await page.getByRole('button', { name: 'Apagar a conta' }).click()
  await expect(page.getByRole('dialog', { name: 'Apagar a sua conta?' })).toBeVisible()
  await page.getByRole('button', { name: 'Cancelar' }).click()
  await expect(page.getByRole('dialog')).toHaveCount(0)
  expect(problems).toEqual([])
})

test('a system is linked by its address and a key that goes to the vault', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, '/?scene=teams#/configuracoes/aparencia')
  // An address and a key are typed in the advanced mode.
  await page.getByRole('switch', { name: 'Modo avançado' }).check()
  await page.evaluate(() => (location.hash = '#/conversa/faculdade'))
  await page.getByRole('button', { name: 'Mais opções' }).click()
  await page.getByRole('button', { name: 'Conectar um sistema' }).click()
  const dialog = page.getByRole('dialog', { name: 'Conectar um sistema' })
  await dialog.getByRole('radio', { name: 'Endereço' }).check()
  await dialog.getByRole('textbox', { name: 'Nome' }).fill('Portal')
  await dialog.getByRole('textbox', { name: 'Endereço' }).fill('https://portal.exemplo.com.br')
  await dialog.getByLabel('Chave').fill('chave-de-exemplo')
  await clean(page)
  await dialog.getByRole('button', { name: 'Conectar' }).click()

  await expect(dialog).toHaveCount(0)
  const said = page.locator('article').filter({ hasText: 'Conectei Portal' })
  await expect(said).toContainText('https://portal.exemplo.com.br')
  await expect(said).not.toContainText('chave-de-exemplo')
  expect(problems).toEqual([])
})
