/** A task in parts, how urgent it is, and how the bots did. */
import AxeBuilder from '@axe-core/playwright'
import { expect, test, type Page } from '@playwright/test'
import { atDrawingHour } from './drawingDay'
import { problemsOf } from './problems'

const clean = async (page: Page) => expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([])
const column = (page: Page, name: string) => page.getByRole('region', { name, exact: true })
const panel = (page: Page) => page.getByRole('complementary', { name: 'Tarefa escolhida' })

async function open(page: Page, address: string): Promise<void> {
  await atDrawingHour(page)
  await page.goto(address)
  await expect(page.getByRole('main').first()).toBeVisible()
}

test('the urgent is first, and a task in parts is one card with how many are done', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, '/?scene=parts#/quadro')
  const todo = column(page, 'A fazer').getByRole('article')
  await expect(todo.first()).toContainText('Urgente')
  await expect(todo.first()).toContainText('Quem puder')
  await expect(column(page, 'Fazendo').getByRole('article')).toHaveCount(2)
  await expect(column(page, 'Fazendo').getByRole('article').first()).toContainText('2 de 5 partes')
  await expect(page.getByRole('article').filter({ hasText: 'Mandar os convites' })).toHaveCount(0)
  expect(problems).toEqual([])
})

test('parts are seen, checked and added beside the board, by the keyboard too', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, '/?scene=parts#/quadro')
  await page.getByRole('button', { name: 'Festa do Théo', exact: true }).press('Enter')
  await page.getByRole('button', { name: 'Pressa e partes', exact: true }).press('Enter')
  await expect(panel(page)).toContainText('2 de 5')
  await expect(panel(page)).toContainText('Depois de Preço do salão')
  await clean(page)

  await panel(page).getByRole('radio', { name: 'Urgente' }).check()
  await expect(panel(page).getByRole('radio', { name: 'Urgente' })).toBeChecked()
  await panel(page).getByRole('button', { name: 'Marcar Preço do salão como pronta' }).press('Space')
  await expect(panel(page)).toContainText('3 de 5')

  await panel(page).getByRole('button', { name: 'Nova parte' }).click()
  const form = page.getByRole('dialog', { name: 'Nova parte' })
  await form.getByRole('textbox', { name: 'Nome' }).fill('Escolher o bolo')
  await form.getByRole('button', { name: 'Salvar' }).click()
  await expect(panel(page)).toContainText('3 de 6')

  await panel(page).getByRole('link', { name: 'Fechar' }).click()
  await expect(panel(page)).toHaveCount(0)
  await expect(page).toHaveURL(/#\/quadro$/)
  expect(problems).toEqual([])
})

test('a phone shows the parts as a screen, with the way back', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await open(page, '/?scene=parts#/quadro/festa/partes')
  await expect(page.getByRole('heading', { name: 'Festa do Théo' })).toBeVisible()
  await expect(page.getByRole('article')).toHaveCount(0)
  await clean(page)
  await page.getByRole('link', { name: 'Voltar' }).click()
  await expect(page.getByRole('article').first()).toBeVisible()
})

test('how the bots did is one button away from the board, and work is shared from there', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, '/?scene=parts#/quadro')
  await page.getByRole('link', { name: 'Rendimento', exact: true }).click()
  await expect(page.getByRole('row', { name: /Rui/ })).toContainText('63%')
  await expect(page.getByText('Atrasou 3 de 8.')).toBeVisible()
  await clean(page)
  await page.getByRole('radio', { name: 'Mês' }).check()
  await expect(page.getByRole('radio', { name: 'Mês' })).toBeChecked()
  await page.getByRole('button', { name: 'Dividir com Dora' }).click()
  await expect(page.getByRole('button', { name: 'Dividir com Dora' })).toBeEnabled()
  expect(problems).toEqual([])
})

test('a team tells how it did beside its conversation and its panel', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, '/?scene=teams#/equipe/faculdade')
  await page.getByRole('radio', { name: 'Rendimento' }).check()
  await expect(page.getByText('De segunda até agora')).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Cada bot' })).toBeVisible()
  await clean(page)
  await page.getByRole('radio', { name: 'Painel' }).check()
  await expect(page.getByRole('heading', { name: 'Quem cuida' })).toBeVisible()
  expect(problems).toEqual([])
})
