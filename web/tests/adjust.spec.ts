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
  const card = page.getByRole('region', { name: 'Ativar Resumo da manhã' })
  await expect(card).toContainText('Pausada')
  await expect(card.getByText('Ativa', { exact: true })).toBeVisible()
  await expect(card.getByRole('button', { name: 'Autorizar sempre' })).toHaveCount(0)

  await card.getByRole('button', { name: 'Ativar' }).click()

  await expect(card).toHaveCount(0)
  await expect(page.getByText('Resumo da manhã: ativa')).toBeVisible()
  expect(problems).toEqual([])
})

test('saying no changes nothing', async ({ page }) => {
  const problems = await conversation(page)

  await press(page, 'Agora não')

  await expect(page.getByRole('region', { name: 'Ativar Resumo da manhã' })).toHaveCount(0)
  await expect(page.getByText('Resumo da manhã: ativa')).toHaveCount(0)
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

const more = async (page: Page): Promise<string[]> => {
  const problems = problemsOf(page)
  await page.goto('/?scene=still#/conversa/mudar')
  await expect(page.getByRole('region', { name: 'Desativar o Codex' })).toBeVisible()
  return problems
}

test('before turning one off, the card says which bots use it and where each goes', async ({ page }) => {
  const problems = await more(page)
  const card = page.getByRole('region', { name: 'Desativar o Codex' })
  await expect(card.getByRole('term')).toHaveText(['Codex', 'Tobias', 'Rui'])
  await expect(card.getByRole('definition').first()).toContainText('Desativado')

  await card.getByRole('button', { name: 'Desativar' }).click()

  await expect(card).toHaveCount(0)
  await expect(page.getByText('Codex: desativado')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Desfazer: Codex: desativado' })).toBeVisible()
  expect(problems).toEqual([])
})

test('several changes take one yes and one undo', async ({ page }) => {
  const problems = await more(page)
  const card = page.getByRole('region', { name: 'Modo férias' })
  await expect(card.getByRole('term')).toHaveText(['Silêncio', 'Resumo da manhã'])

  await card.getByRole('button', { name: 'Mudar' }).click()
  await press(page, 'Desfazer: Modo férias')

  await expect(page.getByRole('button', { name: 'Desfazer: Modo férias' })).toHaveCount(0)
  await expect(page.getByText('Desfeito')).toBeVisible()
  expect(problems).toEqual([])
})

test('what was done without a bot is said, and undone by one touch', async ({ page }) => {
  const problems = await more(page)
  await expect(page.getByText('Na lista', { exact: true })).toBeVisible()

  await press(page, 'Desfazer: leite')

  await expect(page.getByText('Desfeito')).toBeVisible()
  expect(problems).toEqual([])
})

test('the search offers to change the look, at once and to be given back', async ({ page }) => {
  const problems = await conversation(page)
  await page.keyboard.press('ControlOrMeta+k')

  await page.getByRole('combobox', { name: 'Buscar nas conversas' }).fill('escuro')
  // Under an answer of the conversation behind there is a row of the same name.
  const search = page.getByRole('dialog', { name: 'Buscar' })
  await search.getByRole('button', { name: 'Mudar: Tema: escuro' }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await search.getByRole('button', { name: 'Desfazer: Tema: escuro' }).click()

  await expect(page.locator('html')).not.toHaveAttribute('data-theme', 'dark')
  expect(problems).toEqual([])
})
