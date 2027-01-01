import AxeBuilder from '@axe-core/playwright'
import { expect, test, type Page } from '@playwright/test'
import { problemsOf } from './problems'
import { putReady } from './readyThings'

/** The ready things are two parts of the store: the bots, and the routines and flows. */
const open = async (page: Page, view: 'bots' | 'rotinas' = 'bots', scene = 'still') => {
  await page.goto(`/?scene=${scene}#/prontos/${view}`)
  await expect(cards(page).first()).toBeVisible()
}
const cards = (page: Page) => page.getByRole('main').getByRole('heading', { level: 3 })
const accessible = async (page: Page) =>
  expect((await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa']).analyze()).violations).toEqual([])

test('the things are found by subject and by name, and each says what it may do', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page)
  await expect(cards(page).first()).toHaveText('Casa e compras')
  await expect(page.getByRole('listitem').filter({ hasText: 'Contas do mês' })).toContainText('Lê o e-mail. Nunca paga')
  await expect(page.getByRole('listitem').filter({ hasText: 'Casa e compras' })).toContainText('Só escreve nas suas listas')
  await accessible(page)
  await page.getByRole('radio', { name: 'Rotinas e fluxos' }).check()
  await expect(page.getByRole('listitem').filter({ hasText: 'Um escreve, outro confere' })).toContainText('Aguarda a sua aprovação')
  await page.getByRole('radio', { name: 'Saúde' }).check()
  await expect(cards(page)).toHaveText(['Hora do remédio'])
  await page.getByRole('radio', { name: 'Tudo', exact: true }).last().check()
  await page.getByRole('searchbox', { name: 'Buscar na loja' }).fill('faculdade')
  await expect(cards(page)).toHaveText(['Trabalho da faculdade'])
  await page.getByRole('searchbox', { name: 'Buscar na loja' }).fill('nada disto')
  await expect(page.getByText('Nada com esse nome.')).toBeVisible()
  expect(problems).toEqual([])
})

test('a bot is read before it is put, and then it is one the person has', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page)
  await page.getByRole('button', { name: 'Adicionar Estudo' }).click()
  const dialog = page.getByRole('dialog', { name: 'Conheça antes de aceitar' })
  await expect(dialog.getByRole('heading', { name: 'Nico' })).toBeVisible()
  await expect(dialog).toContainText('O que Nico pode fazer: Lê os seus arquivos.')
  await accessible(page)
  await dialog.getByRole('button', { name: 'Aceitar' }).click()
  await expect(page.getByRole('textbox', { name: 'Nome' })).toHaveValue('Nico')
  await page.evaluate(() => (location.hash = '#/prontos/bots'))
  await expect(page.getByRole('listitem').filter({ hasText: 'Divide a matéria' })).toContainText('Você já tem')
  await expect(page.getByRole('button', { name: 'Adicionar Estudo' })).toHaveCount(0)
  expect(problems).toEqual([])
})

test('a flow asks who does each step, and nobody is chosen beforehand', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, 'rotinas')
  await page.getByRole('button', { name: 'Adicionar Responder clientes' }).click()
  const dialog = page.getByRole('dialog')
  const accept = dialog.getByRole('button', { name: 'Aceitar' })
  await expect(accept).toBeDisabled()
  await expect(dialog.getByRole('combobox')).toHaveCount(2)
  await accessible(page)
  await putReady(dialog, 'Nina')
  await expect(page).toHaveURL(/#\/fluxos\//)
  await expect(page.getByText('Responder clientes').first()).toBeVisible()
  expect(problems).toEqual([])
})

test('a routine arrives off, and says which app it needs that is not linked', async ({ page }) => {
  await open(page, 'rotinas')
  await page.getByRole('button', { name: 'Adicionar Bom dia' }).first().click()
  const dialog = page.getByRole('dialog')
  await expect(dialog).toContainText('Precisa do app E-mail, que ainda não está conectado.')
  await putReady(dialog, 'Ivo')
  await expect(page).toHaveURL(/#\/rotinas\//)
  await expect(page.getByRole('switch', { name: /Bom dia/ }).first()).not.toBeChecked()
})

test('who only reads is offered nothing to put', async ({ page }) => {
  await open(page, 'bots', 'viewer')
  await expect(page.getByRole('button', { name: /^Adicionar / })).toHaveCount(0)
})
