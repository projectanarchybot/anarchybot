import { expect, test, type Page } from '@playwright/test'
import { photographed } from './photos'

const name = (page: Page) => page.getByRole('textbox', { name: 'Nome da rotina' })
const save = (page: Page) => page.getByRole('button', { name: 'Salvar' }).click()
const main = (page: Page) => page.getByRole('main')

async function open(page: Page, app = 'Rotinas') {
  // By its address: a phone has no sidebar to go by.
  await page.goto(`/?scene=still#/${app === 'Rotinas' ? 'rotinas' : 'automacoes'}`)
  await expect(page.getByRole('heading', { level: 1, name: app })).toBeVisible()
}

async function routine(page: Page, which = 'Conferir os testes da noite') {
  await main(page).getByRole('link', { name: new RegExp(which) }).click()
  await expect(name(page)).toHaveValue(which)
}

/** The routine open goes into a folder made for it. */
async function filed(page: Page, folder: string, of = 'Conferir os testes da noite') {
  await page.getByRole('button', { name: `Opções de ${of}` }).click()
  await page.getByRole('button', { name: 'Nova pasta' }).click()
  await page.getByRole('dialog').getByRole('textbox').fill(folder)
  await page.getByRole('dialog').getByRole('button', { name: 'Salvar' }).click()
  await expect(page.getByRole('dialog')).toHaveCount(0)
}

test('the list is what opens, and the week and the month show what ran and what comes', async ({ page }) => {
  await open(page)
  await expect(page.getByRole('radio', { name: 'Lista' })).toBeChecked()
  await page.getByRole('radio', { name: 'Semana' }).check()
  const days = page.getByRole('group', { name: 'Dias' }).getByRole('button')
  await expect(days).toHaveCount(7)
  await expect(page.getByRole('heading', { name: 'Hoje' })).toBeVisible()
  await page.getByRole('button', { name: 'Semana seguinte' }).click()
  await expect(page.getByRole('heading', { name: 'Hoje' })).toHaveCount(0)
  await page.getByRole('radio', { name: 'Mês' }).check()
  await expect(days.nth(27)).toBeVisible()
  await page.getByRole('radio', { name: 'Lista' }).check()
  await expect(main(page).getByRole('link', { name: /Conferir os testes da noite/ })).toBeVisible()
})

test('a folder is made, renamed and removed, and what it had stays', async ({ page }) => {
  await open(page)
  await routine(page)
  await filed(page, 'Trabalho')
  const folder = main(page).getByRole('region', { name: 'Trabalho' })
  await expect(folder.getByRole('link', { name: /Conferir os testes da noite/ })).toBeVisible()

  await folder.getByRole('button', { name: 'Trabalho', exact: false }).first().click()
  await expect(folder.getByRole('link', { name: /Conferir/ })).toHaveCount(0)

  await page.getByRole('button', { name: 'Opções da pasta Trabalho' }).click()
  await page.getByRole('button', { name: 'Apagar pasta' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Apagar pasta' }).click()
  await expect(folder).toHaveCount(0)
  await expect(main(page).getByRole('link', { name: /Conferir os testes da noite/ })).toBeVisible()
})

test('a routine is dragged into a folder', async ({ page }) => {
  await open(page)
  await routine(page)
  await filed(page, 'Casa')
  const folder = main(page).getByRole('region', { name: 'Casa' })
  await main(page).getByRole('link', { name: /Atualizar dependências/ }).dragTo(folder.getByRole('button', { expanded: true }))
  await expect(folder.getByRole('link', { name: /Atualizar dependências/ })).toBeVisible()
})

test('a routine takes more hours, and what to do while it is still going', async ({ page }) => {
  await open(page)
  await routine(page)
  await page.getByRole('button', { name: 'Mais um horário' }).click()
  await expect(page.getByLabel('Hora 2')).toHaveValue('08:00')
  await page.getByText('Mais opções').click()
  await page.getByRole('radio', { name: /Pular esta vez/ }).check()
  await save(page)
  await expect(main(page).getByRole('link', { name: /Conferir os testes da noite/ })).toContainText('7:00 e 8:00')
  await page.getByRole('button', { name: 'Remover 7:00' }).click()
  await save(page)
  await expect(page.getByLabel('Hora', { exact: true })).toHaveValue('08:00')
  await expect(page.getByRole('radio', { name: /Pular esta vez/ })).toBeChecked()
})

test('who called a routine is told, and an automation is filed too', async ({ page }) => {
  await open(page)
  await routine(page, 'Erro novo no site')
  await expect(page.getByRole('heading', { name: 'Quem chamou' })).toBeVisible()
  await expect(page.getByText('O segredo não era o certo')).toBeVisible()

  await open(page, 'Automações')
  await filed(page, 'Escola', 'Chega e-mail da escola')
  await expect(main(page).getByRole('region', { name: 'Escola' }).getByRole('listitem')).toHaveCount(1)
})

/** A Wednesday at noon: some of the day has run and some is still to come. */
const noon = (page: Page) => page.clock.setFixedTime(new Date('2027-01-06T12:00:00-03:00'))

const onTheDay = (page: Page, said: string) => main(page).getByRole('listitem').filter({ hasText: said })

test('routines of an interval are on the calendar, and a day says how many faces it does not show', async ({ page }) => {
  await noon(page)
  await open(page)
  await page.getByRole('radio', { name: 'Semana' }).check()
  await expect(onTheDay(page, 'Daqui a 4 horas')).toContainText('Ler os erros do sistema')
  await page.getByRole('radio', { name: 'Mês' }).check()
  const days = page.getByRole('group', { name: 'Dias' }).getByRole('button')
  // What a screen reader says holds what is written on the day.
  await expect(days.filter({ hasText: '+1' }).first()).toHaveAccessibleName(/^\d+ \+1, segunda-feira/)
})

test('an automation waited for by a day is on the calendar', async ({ page }) => {
  await noon(page)
  await open(page, 'Automações')
  await main(page).getByRole('link', { name: /Chega e-mail da escola/ }).click()
  await page.getByRole('button', { name: 'Mais sobre Quando', exact: true }).click()
  await page.getByRole('button', { name: 'Se não acontecer', exact: true }).click()
  await page.getByRole('combobox', { name: 'Até quando' }).selectOption('week:3')
  await save(page)
  await page.getByRole('link', { name: 'Rotinas', exact: true }).click()
  await page.getByRole('radio', { name: 'Semana' }).check()
  await expect(onTheDay(page, 'Daqui a 11 horas')).toContainText('Chega e-mail da escola')
})

photographed('the week of the routines', 'f506', async (page) => {
  await noon(page)
  await open(page)
  await page.getByRole('radio', { name: 'Semana' }).check()
  await expect(onTheDay(page, 'Daqui a 4 horas')).toContainText('Ler os erros do sistema')
})

photographed('the month of the routines', 'f506-mes', async (page) => {
  await noon(page)
  await open(page)
  await page.getByRole('radio', { name: 'Mês' }).check()
  await expect(onTheDay(page, 'Daqui a 4 horas')).toContainText('Ler os erros do sistema')
})

photographed('the folders of the routines', 'f397', async (page) => {
  await open(page)
  await routine(page)
  await filed(page, 'Casa')
  // Back to the list, which on a phone the form covers; loading again would forget the folder.
  await page.evaluate(() => (location.hash = '#/rotinas'))
  await expect(main(page).getByRole('region', { name: 'Casa' })).toBeVisible()
})

photographed('several hours of a routine', 'f507', async (page) => {
  await open(page)
  await routine(page)
  await page.getByRole('button', { name: 'Mais um horário' }).click()
  await page.getByLabel('Hora 2').scrollIntoViewIfNeeded()
})

photographed('what a routine does while the one before goes on', 'f513', async (page) => {
  await open(page)
  await routine(page)
  await page.getByText('Mais opções').click()
  await page.getByRole('radio', { name: /Executar em paralelo/ }).scrollIntoViewIfNeeded()
})

photographed('who called a routine', 'f515', async (page) => {
  await open(page)
  await routine(page, 'Erro novo no site')
  await page.getByText('O segredo não era o certo').scrollIntoViewIfNeeded()
})
