import { expect, test, type Page } from '@playwright/test'

const name = (page: Page) => page.getByRole('textbox', { name: 'Nome da rotina' })
const task = (page: Page) => page.getByRole('textbox', { name: 'O que fazer' })
// The sidebar has conversations of the same names.
const inList = (page: Page, routine: string) => page.getByRole('main').getByRole('link', { name: new RegExp(routine) })
const save = (page: Page) => page.getByRole('button', { name: 'Salvar' }).click()

async function open(page: Page) {
  await page.goto('/?scene=still#/conversas')
  await page.getByRole('link', { name: 'Rotinas' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Rotinas' })).toBeVisible()
}

test('a routine is made, changed, run and removed', async ({ page }) => {
  await open(page)
  await page.getByRole('link', { name: 'Nova rotina' }).click()
  await name(page).fill('Olhar os avisos')
  await task(page).fill('Leia os avisos do compilador.')
  await page.getByRole('checkbox', { name: 'sábado' }).check()
  await save(page)
  await expect(inList(page, 'Olhar os avisos')).toHaveAttribute('aria-current', 'page')
  await expect(inList(page, 'Olhar os avisos')).toContainText('9:00')

  await page.getByRole('radio', { name: 'Intervalo' }).check()
  await save(page)
  await expect(inList(page, 'Olhar os avisos')).toContainText('A cada 4 horas')

  await page.getByRole('button', { name: 'Fazer agora' }).click()
  await expect(inList(page, 'Olhar os avisos')).toContainText('Trabalhando')

  await page.getByRole('button', { name: 'Apagar', exact: true }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Apagar Olhar os avisos' }).click()
  await expect(inList(page, 'Olhar os avisos')).toHaveCount(0)
})

test('a routine is turned off in the list', async ({ page }) => {
  await open(page)
  const on = page.getByRole('switch', { name: 'Ligar Conferir os testes da noite' })
  await expect(on).toBeChecked()
  await on.click()
  await expect(on).not.toBeChecked()
  await expect(inList(page, 'Conferir os testes da noite')).toContainText('Desligada')
})

test('a new address is shown once, after the person agrees', async ({ page }) => {
  await open(page)
  await inList(page, 'Erro novo no site').click()
  await expect(page.getByText('Só este computador alcança o endereço')).toBeVisible()
  await page.getByRole('button', { name: 'Criar novo endereço' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Criar novo endereço' }).click()
  await expect(page.getByText('Copie agora')).toBeVisible()
  await expect(page.getByText(/curl -X POST .*\/call\/site/)).toBeVisible()

  await inList(page, 'Resumo do mês').click()
  await inList(page, 'Erro novo no site').click()
  await expect(page.getByText('Copie agora')).toHaveCount(0)
})

test('what was not saved is only lost when the person says so', async ({ page }) => {
  await open(page)
  await inList(page, 'Conferir os testes da noite').click()
  await task(page).fill('Outra coisa')
  await inList(page, 'Atualizar dependências').click()
  const question = page.getByRole('dialog', { name: 'Descartar as mudanças?' })
  await question.getByRole('button', { name: 'Continuar editando' }).click()
  await expect(task(page)).toHaveValue('Outra coisa')
})

test('on a phone a routine opens on a screen of its own', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/?scene=still#/conversas')
  await page.getByRole('link', { name: 'Apps' }).click()
  await page.getByRole('navigation', { name: 'Seções' }).getByRole('link', { name: 'Rotinas' }).click()
  await inList(page, 'Conferir os testes da noite').click()
  await expect(name(page)).toHaveValue('Conferir os testes da noite')
  await expect(page.getByRole('heading', { level: 1, name: 'Rotinas' })).toHaveCount(0)
  await page.getByRole('link', { name: 'Voltar' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Rotinas' })).toBeVisible()
})
