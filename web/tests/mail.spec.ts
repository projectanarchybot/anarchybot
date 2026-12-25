import { expect, test, type Page } from '@playwright/test'
import { atDrawingHour } from './drawingDay'

const press = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).click()
const row = (page: Page, name: string) => page.getByRole('link', { name, exact: true })
const written = (page: Page) => page.getByRole('textbox', { name: 'Texto', exact: true })
const confirm = (page: Page, name: string) => page.getByRole('dialog').getByRole('button', { name, exact: true }).click()

async function open(page: Page) {
  await atDrawingHour(page)
  await page.goto('/?scene=life#/email')
  await expect(page.getByText('Ivo escreveu do seu jeito')).toBeVisible()
}

test('a reply ready is read, changed and sent', async ({ page }) => {
  await open(page)
  await expect(written(page)).toHaveValue(/Confirmo a presença do Théo/)
  await written(page).fill('Vamos, sim.')
  await press(page, 'Enviar')
  await expect(page.getByText('Abra uma mensagem para ler.')).toBeVisible()
  await expect(page.getByText('Resposta pronta, falta você')).toBeVisible()
  await row(page, 'Carla Mendes').click()
  await expect(written(page)).toHaveValue(/Levamos a sobremesa/)
})

test('a bot writes the reply again, shorter', async ({ page }) => {
  await open(page)
  await press(page, 'Mais curta')
  await expect(written(page)).toHaveValue('Confirmo a presença do Théo no passeio de quinta. Obrigada, Marina')
})

test('what had no answer is chased with a draft', async ({ page }) => {
  await open(page)
  await press(page, 'Cobrar')
  await expect(written(page)).toHaveValue('Olá! Conseguiu ver a minha mensagem?')
  await expect(page.getByText('Para oficina@exemplo.com')).toBeVisible()
})

test('a message is put away and brought back', async ({ page }) => {
  await open(page)
  await row(page, 'Correios').click()
  await press(page, 'Arquivar ou mover')
  await press(page, 'Arquivar')
  await expect(page.getByText('Arquivado.')).toBeVisible()
  await expect(row(page, 'Correios')).toHaveCount(0)
  await press(page, 'Desfazer')
  await expect(row(page, 'Correios')).toBeVisible()
})

test('newsletters are left only after a yes', async ({ page }) => {
  await open(page)
  await press(page, 'Sair deles')
  await confirm(page, 'Sair')
  await expect(page.getByText('boletins que você nunca abriu')).toHaveCount(0)
})

test('the list is narrowed by account and by words', async ({ page }) => {
  await open(page)
  await press(page, 'Trabalho')
  await expect(row(page, 'Banco')).toBeVisible()
  await expect(row(page, 'Correios')).toHaveCount(0)
  await press(page, 'Todas')
  // The menu has a search of its own, of everything.
  await page.getByRole('main').getByRole('button', { name: 'Buscar', exact: true }).click()
  await page.getByRole('searchbox', { name: 'Buscar na lista' }).fill('fatura')
  await expect(row(page, 'Banco')).toBeVisible()
  await expect(row(page, 'Correios')).toHaveCount(0)
})

test('a new message is written and sent', async ({ page }) => {
  await open(page)
  await press(page, 'Escrever')
  const form = page.getByRole('dialog', { name: 'Escrever' })
  await form.getByLabel('Para', { exact: true }).fill('rita@exemplo.com')
  await form.getByLabel('Assunto', { exact: true }).fill('Domingo')
  await form.getByLabel('Texto', { exact: true }).fill('Te espero ao meio-dia.')
  await form.getByRole('button', { name: 'Enviar' }).click()
  await expect(form).toHaveCount(0)
})

test('e-mail is linked from the app, and a wrong password is said', async ({ page }) => {
  await atDrawingHour(page)
  await page.goto('/?scene=day#/email')
  await page.getByLabel('Seu e-mail').fill('marina@exemplo.com')
  await page.getByLabel('Senha de aplicativo').fill('errada')
  await press(page, 'Ligar')
  await expect(page.getByRole('alert')).toContainText('Não deu para ligar')
  await page.getByLabel('Senha de aplicativo').fill('senha-do-app')
  await press(page, 'Ligar')
  await expect(row(page, 'Correios')).toBeVisible()
})

test('on a phone a message has a page of its own', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await atDrawingHour(page)
  await page.goto('/?scene=life#/email')
  await row(page, 'Escola Girassol').click()
  await expect(page.getByRole('heading', { name: 'Confirmação do passeio' })).toBeVisible()
  await page.getByRole('link', { name: 'Voltar' }).click()
  await expect(row(page, 'Correios')).toBeVisible()
})
