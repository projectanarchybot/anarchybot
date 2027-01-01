import { expect, test, type Page } from '@playwright/test'
import { atDrawingHour } from './drawingDay'

const press = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).click()
const inList = (page: Page, routine: string) => page.getByRole('main').getByRole('link', { name: new RegExp(routine) })
const news = (page: Page) => page.getByRole('switch', { name: /Só falar quando houver novidade/ })
const check = (page: Page) => page.getByRole('combobox', { name: 'Conferir antes' })
const until = (page: Page) => page.getByRole('combobox', { name: 'Até quando' })

async function open(page: Page, path: string) {
  await atDrawingHour(page)
  await page.goto(path)
}

test('a routine of today gains no rule by being opened and saved', async ({ page }) => {
  await open(page, '/?scene=still#/rotinas/testes')
  await expect(news(page)).not.toBeChecked()
  await expect(check(page)).toHaveValue('')
  await expect(until(page)).toHaveValue('forever')
  await press(page, 'Salvar')
  await inList(page, 'Atualizar dependências').click()
  await expect(page.getByRole('dialog')).toHaveCount(0)
})

test('the three rules of a routine are chosen, kept and taken back', async ({ page }) => {
  await open(page, '/?scene=still#/rotinas/testes')
  await news(page).check()
  await check(page).selectOption({ label: 'Se uma página mudou' })
  await page.getByRole('textbox', { name: 'Página' }).fill('loja.example/promocao')
  await expect(page.getByText('Se não mudou, o bot nem começa')).toBeVisible()
  await until(page).selectOption({ label: 'Até um dia' })
  await page.getByLabel('Último dia').fill('2027-02-14')
  await press(page, 'Salvar')

  await inList(page, 'Atualizar dependências').click()
  await inList(page, 'Conferir os testes da noite').click()
  await expect(news(page)).toBeChecked()
  await expect(page.getByRole('textbox', { name: 'Página' })).toHaveValue('loja.example/promocao')
  await expect(page.getByLabel('Último dia')).toHaveValue('2027-02-14')

  await news(page).uncheck()
  await check(page).selectOption({ label: 'Não conferir' })
  await until(page).selectOption({ label: 'Sempre' })
  await press(page, 'Salvar')
  await inList(page, 'Atualizar dependências').click()
  await inList(page, 'Conferir os testes da noite').click()
  await expect(news(page)).not.toBeChecked()
  await expect(check(page)).toHaveValue('')
  await expect(until(page)).toHaveValue('forever')
})

test('a task is chosen for what is checked, and a flow has no quiet run', async ({ page }) => {
  await open(page, '/?scene=board#/rotinas/nova')
  await check(page).selectOption({ label: 'Se uma tarefa foi feita' })
  await expect(page.getByRole('combobox', { name: 'Tarefa' }).getByRole('option')).not.toHaveCount(1)
  await check(page).selectOption({ label: 'Se uma conversa terminou' })
  await page.getByRole('combobox', { name: 'Conversa' }).selectOption({ label: 'Lista de compras' })
  await page.getByRole('radio', { name: 'Um fluxo' }).check()
  await expect(news(page)).toHaveCount(0)
})

test('a run with nothing to tell is said on the card and leads nowhere', async ({ page }) => {
  await open(page, '/?scene=rules#/rotinas/passagem')
  await expect(inList(page, 'Preço da passagem')).toContainText('Sem novidade hoje')
  await expect(inList(page, 'Resumo do e-mail')).toContainText('Feita hoje')
  const form = page.getByRole('complementary', { name: 'Preço da passagem' })
  await expect(form.getByText('Sem novidade', { exact: true })).toBeVisible()
  await expect(form.getByRole('link', { name: /Hoje/ })).toHaveCount(0)
})

test('what the bots will come back to is read, followed and cancelled', async ({ page }) => {
  await open(page, '/?scene=rules#/rotinas')
  const left = page.getByRole('region', { name: 'Pendências agendadas' })
  await expect(left.getByRole('listitem')).toContainText(['Hoje, 18:00', 'Até 15 de janeiro', 'Até domingo'])
  await press(page, 'Cancelar Ver se o boleto chegou')
  await expect(left.getByRole('listitem')).toHaveCount(2)
  await expect(page.getByRole('button', { name: 'Cancelar Avisar quando abrir a inscrição' })).toBeFocused()
  await press(page, 'Cancelar Avisar quando abrir a inscrição')
  await left.getByRole('link', { name: /lista de compras/ }).click()
  await expect(page).toHaveURL(/#\/conversa\/casa$/)

  await page.goBack()
  await press(page, 'Cancelar Contar quando a lista de compras acabar')
  await expect(left).toHaveCount(0)
})

for (const answer of ['Continuar', 'Pausar']) {
  test(`the question about the routines is answered with ${answer} on the first screen`, async ({ page }) => {
    await open(page, '/?scene=away')
    const card = page.getByRole('article', { name: 'Continuo com as rotinas?' })
    await expect(card).toContainText('São 4 rotinas ligadas. Sem resposta, elas param amanhã.')
    await expect(page.getByRole('status').first()).toContainText('Um espera você.')
    await press(page, answer)
    await expect(card).toHaveCount(0)
    await expect(page.getByRole('status').first()).not.toContainText('espera você')
    await page.getByRole('link', { name: 'Rotinas' }).first().click()
    await expect(page.getByRole('switch', { name: 'Ativar Contas que vencem' })).toBeChecked({ checked: answer === 'Continuar' })
  })
}

async function linkMail(page: Page) {
  await open(page, '/?scene=day#/email')
  await page.getByLabel('Seu e-mail').fill('marina@exemplo.com')
  await page.getByLabel('Senha de aplicativo').fill('senha-do-app')
  await press(page, 'Conectar')
  await expect(page.getByRole('heading', { name: 'E-mail conectado' })).toBeVisible()
}

test('ready routines are offered once the e-mail is linked, and what is on is made', async ({ page }) => {
  await linkMail(page)
  await expect(page.getByRole('switch', { name: /Resumo do e-mail/ })).toBeChecked()
  await expect(page.getByRole('switch', { name: /Contas que chegam/ })).not.toBeChecked()
  await page.getByRole('switch', { name: /Convites para a agenda/ }).check()
  // Nobody is chosen for the person: what is on waits for who does it.
  await expect(page.getByRole('button', { name: 'Começar', exact: true })).toBeDisabled()
  await page.getByRole('combobox', { name: 'Quem faz' }).selectOption({ index: 1 })
  await press(page, 'Começar')
  await expect(page.getByRole('heading', { name: 'E-mail conectado' })).toHaveCount(0)

  await page.getByRole('link', { name: 'Rotinas' }).click()
  // The day of the demonstration already has one of this name.
  await expect(inList(page, 'Resumo do e-mail')).toHaveCount(2)
  await page.getByRole('link', { name: 'Automações' }).click()
  await expect(page.getByRole('link', { name: /Convites para a agenda/ })).toBeVisible()
  await expect(page.getByRole('link', { name: /Contas que chegam/ })).toHaveCount(0)

  // Offered once: going back to the app shows only the app.
  await page.evaluate(() => (location.hash = '#/email'))
  await expect(page.getByRole('link', { name: 'Correios', exact: true })).toBeVisible()
  await expect(page.getByRole('heading', { name: 'E-mail conectado' })).toHaveCount(0)
})

test('on a phone the offer of a calendar is a screen of its own, and may be declined', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await open(page, '/?scene=day#/agenda')
  await page.getByLabel('Seu e-mail').fill('marina@exemplo.com')
  await page.getByLabel('Senha de aplicativo').fill('senha-do-app')
  await press(page, 'Conectar')
  await expect(page.getByRole('heading', { name: 'Agenda conectada' })).toBeVisible()
  await press(page, 'Agora não')
  await expect(page.getByRole('group', { name: 'Dias' })).toBeVisible()
})
