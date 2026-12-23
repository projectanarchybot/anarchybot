import { expect, test, type Page } from '@playwright/test'
import { problemsOf } from './problems'

const press = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).click()

async function conversation(page: Page): Promise<string[]> {
  const problems = problemsOf(page)
  await page.goto('/?scene=still#/conversa/ajustes')
  await expect(page.getByRole('button', { name: 'Abrir: Conta de e-mail' })).toBeVisible()
  return problems
}

test('what was done at once is said with how it was, and is undone by one touch', async ({ page }) => {
  const problems = await conversation(page)
  await expect(page.getByText('Tema: escuro')).toBeVisible()
  await expect(page.getByText('Era claro')).toBeVisible()
  await expect(page.getByText('Silêncio: 22:00 às 7:00')).toBeVisible()

  await press(page, 'Desfazer: Tema: escuro')

  await expect(page.getByText('Desfeito')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Desfazer: Tema: escuro' })).toHaveCount(0)
  expect(problems).toEqual([])
})

test('a change that waits is shown before and after, and done on a yes', async ({ page }) => {
  const problems = await conversation(page)
  const card = page.getByRole('region', { name: 'Ligar Resumo da manhã' })
  await expect(card).toContainText('Pausada')
  await expect(card).toContainText('Ligada')
  await expect(card.getByRole('button', { name: 'Autorizar sempre' })).toHaveCount(0)

  await card.getByRole('button', { name: 'Ligar' }).click()

  await expect(card).toHaveCount(0)
  await expect(page.getByText('Resumo da manhã: ligada')).toBeVisible()
  expect(problems).toEqual([])
})

test('saying no changes nothing', async ({ page }) => {
  const problems = await conversation(page)

  await press(page, 'Agora não')

  await expect(page.getByRole('region', { name: 'Ligar Resumo da manhã' })).toHaveCount(0)
  await expect(page.getByText('Resumo da manhã: ligada')).toHaveCount(0)
  expect(problems).toEqual([])
})

test('the place of what only the person does is opened, and an example is said by a touch', async ({ page }) => {
  const problems = await conversation(page)

  await press(page, 'Deixe as letras maiores')
  await expect(page.locator('p').filter({ hasText: /^Deixe as letras maiores$/ })).toBeVisible()
  await press(page, 'Abrir: Conta de e-mail')

  await expect(page).toHaveURL(/#\/email$/)
  expect(problems).toEqual([])
})
