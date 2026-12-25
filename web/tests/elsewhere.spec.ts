import { expect, test, type Page } from '@playwright/test'
import { atCareHour } from './drawingDay'
import { problemsOf } from './problems'
import { card, dialog } from './regions'
import { composer } from './steer'

async function open(page: Page, state = '') {
  await atCareHour(page)
  await page.goto(`/?scene=still${state}#/configuracoes`)
  await expect(card(page, 'Cópia fora daqui')).toBeVisible()
}

const copies = (page: Page) => card(page, 'Cópia fora daqui')
const place = (page: Page) => dialog(page, 'Cópia fora daqui')

test('a first place asks to keep the key of the copies before it is turned on', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, '&copies=off')
  const toggle = copies(page).getByRole('switch', { name: 'Guardar também em outro lugar' })
  await toggle.click()
  await expect(place(page)).toContainText('exemplo0-exemplo1')
  await place(page).getByRole('button', { name: 'Cancelar' }).click()
  await expect(toggle).not.toBeChecked()

  await toggle.click()
  await place(page).getByLabel('Endereço').fill('https://exemplo.com')
  await place(page).getByLabel('Chave do outro servidor').fill('anb-exemplo')
  await place(page).getByRole('button', { name: 'Salvar' }).click()
  await expect(place(page).getByRole('alert')).toContainText('Guarde a chave')
  await place(page).getByRole('checkbox', { name: 'Guardei a chave' }).check()
  await place(page).getByRole('button', { name: 'Salvar' }).click()
  await expect(place(page)).toHaveCount(0)
  await expect(toggle).toBeChecked()

  await toggle.click()
  await expect(toggle).not.toBeChecked()
  await expect(copies(page).getByLabel('Onde')).toHaveCount(0)
  expect(problems).toEqual([])
})

test('a copy that did not arrive says so, and another kind of place is only kept when saved', async ({ page }) => {
  await open(page, '&copies=failed')
  await expect(copies(page).getByRole('status')).toContainText('A última cópia não chegou lá')
  const where = copies(page).getByLabel('Onde')
  await where.selectOption('bucket')
  await expect(place(page).getByLabel('Região')).toBeVisible()
  await place(page).getByRole('button', { name: 'Cancelar' }).click()
  await expect(where).toHaveValue('server')

  await where.selectOption('bucket')
  await place(page).getByLabel('Endereço').fill('https://exemplo.com/copias')
  await place(page).getByLabel('Chave de acesso').fill('exemplo')
  await place(page).getByLabel('Chave secreta').fill('exemplo')
  await place(page).getByRole('button', { name: 'Salvar' }).click()
  await expect(where).toHaveValue('bucket')
})

test('a key to take the copy of another server is shown once, and taking can stop', async ({ page }) => {
  await open(page)
  await copies(page).getByRole('button', { name: 'Receber a cópia de outro servidor' }).click()
  const made = dialog(page, 'Receber a cópia de outro servidor')
  await expect(made).toContainText('anb-exemplo-')
  await expect(made).toContainText('http://localhost:4317')
  // The last one is the button of the window; the first is its cross.
  await made.getByRole('button', { name: 'Fechar' }).last().click()
  await copies(page).getByRole('button', { name: 'Parar de receber' }).click()
  await expect(copies(page).getByRole('button', { name: 'Receber a cópia de outro servidor' })).toBeVisible()
})

test('when the spare one comes in is chosen with it', async ({ page }) => {
  await page.goto('/?scene=still#/configuracoes')
  await page.getByRole('button', { name: 'Mudar a reserva' }).click()
  const spare = dialog(page, 'Reserva')
  await spare.getByRole('radio', { name: '10%' }).check()
  await spare.getByRole('button', { name: 'Salvar' }).click()
  await expect(spare).toHaveCount(0)
  await expect(page.getByText('Responde quando restar 10% da principal')).toBeVisible()
})

test('which tools of an app spend credits is marked for one bot', async ({ page }) => {
  await page.goto('/?scene=still#/agentes/ivo')
  await page.getByRole('switch', { name: /^GitHub/ }).check()
  const disclosure = page.getByRole('button', { name: 'Gastam créditos' })
  await disclosure.click()
  const generate = page.getByRole('switch', { name: 'generate_image' })
  await expect(generate).toBeChecked()
  const list = page.getByRole('switch', { name: 'list_files' })
  await expect(list).not.toBeChecked()
  await list.check()
  await disclosure.click()
  await expect(list).toHaveCount(0)
  await disclosure.click()
  await expect(list).toBeChecked()
})

test('everyone is called by the last line of the list', async ({ page }) => {
  await page.goto('/?scene=still#/conversas')
  await composer(page).pressSequentially('@')
  await page.getByRole('option', { name: /@todos/ }).click()
  await expect(composer(page)).toHaveValue('@todos ')
})
