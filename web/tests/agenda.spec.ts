import { expect, test, type Page } from '@playwright/test'
import { atDrawingHour } from './drawingDay'

const press = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).click()
const event = (page: Page, title: string) => page.getByRole('button', { name: new RegExp(title) })
const saving = async (page: Page, dialog: string, fields: Record<string, string>) => {
  const form = page.getByRole('dialog', { name: dialog })
  for (const [label, value] of Object.entries(fields)) await form.getByLabel(label, { exact: true }).fill(value)
  await form.getByRole('button', { name: 'Salvar' }).click()
  await expect(form).toHaveCount(0)
}

async function open(page: Page) {
  await atDrawingHour(page)
  await page.goto('/?scene=life#/agenda')
  await expect(event(page, 'Dentista')).toBeVisible()
}

test('a person puts, changes and takes out an appointment', async ({ page }) => {
  await open(page)
  await press(page, 'Marcar algo')
  await saving(page, 'Marcar algo', { Nome: 'Café com a Rita', 'Começa (vazio para o dia todo)': '11:00' })
  await event(page, 'Café com a Rita').click()

  await press(page, 'Mudar')
  await saving(page, 'Mudar', { Nome: 'Café com a Ana' })
  await event(page, 'Café com a Ana').click()

  await press(page, 'Tirar')
  await page.getByRole('dialog').getByRole('button', { name: 'Tirar da agenda' }).click()
  await expect(event(page, 'Café com a Ana')).toHaveCount(0)
})

test('a calendar that is only read offers no change', async ({ page }) => {
  await open(page)
  await event(page, 'Pilates').first().click()
  await expect(page.getByRole('article', { name: 'Pilates' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Mudar', exact: true })).toHaveCount(0)
})

test('a calendar switched off only leaves this screen', async ({ page }) => {
  await open(page)
  await page.getByRole('switch', { name: 'Mostrar Escola do Théo' }).click()
  await expect(event(page, 'Natação do Théo')).toHaveCount(0)
  await page.reload()
  await expect(event(page, 'Dentista')).toBeVisible()
  await expect(event(page, 'Natação do Théo')).toHaveCount(0)
})

test('what a bot asks to put there is answered beside', async ({ page }) => {
  await open(page)
  await expect(page.getByRole('heading', { name: 'Posso marcar?' })).toBeVisible()
  await press(page, 'Marcar')
  await expect(page.getByRole('heading', { name: 'Posso marcar?' })).toHaveCount(0)
})

test('the week goes forward and back', async ({ page }) => {
  await open(page)
  await press(page, 'Próxima semana')
  await expect(page.getByText('28 de dezembro a 3 de janeiro')).toBeVisible()
  await press(page, 'Semana anterior')
  await expect(event(page, 'Dentista')).toBeVisible()
})

test('a calendar is linked from the app before anything is linked', async ({ page }) => {
  await atDrawingHour(page)
  await page.goto('/?scene=day#/agenda')
  await expect(page.getByRole('heading', { name: 'Ligar a agenda' })).toBeVisible()
  await page.getByLabel('Seu e-mail').fill('marina@exemplo.com')
  await page.getByLabel('Senha de aplicativo').fill('senha-do-app')
  await press(page, 'Ligar')
  await expect(event(page, 'Dentista')).toBeVisible()
})

test('on a phone the days are on top and an appointment opens over them', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await open(page)
  await expect(page.getByRole('group', { name: 'Dias' }).getByRole('button')).toHaveCount(7)
  await event(page, 'Dentista').click()
  await expect(page.getByRole('dialog').getByRole('article', { name: 'Dentista' })).toBeVisible()
})
