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

test('a first server is chosen by its name, with nothing typed', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, '&copies=off&places=several')
  const toggle = copies(page).getByRole('switch', { name: 'Guardar também em outro lugar' })
  await toggle.click()
  await expect(place(page).getByLabel('Outro servidor seu')).toBeVisible()
  await expect(place(page).getByRole('textbox')).toHaveCount(0)
  await place(page).getByRole('button', { name: 'Cancelar' }).click()
  await expect(toggle).not.toBeChecked()

  await toggle.click()
  await place(page).getByLabel('Outro servidor seu').selectOption({ label: 'Estudio' })
  await place(page).getByRole('button', { name: 'Salvar' }).click()
  await expect(place(page)).toHaveCount(0)
  await expect(toggle).toBeChecked()
  await expect(copies(page)).toContainText('Vai para Estudio')

  await toggle.click()
  await expect(toggle).not.toBeChecked()
  await expect(copies(page).getByLabel('Onde')).toHaveCount(0)
  expect(problems).toEqual([])
})

test('with no other server on the account, it says so and offers no save', async ({ page }) => {
  await open(page, '&copies=off')
  await copies(page).getByRole('switch', { name: 'Guardar também em outro lugar' }).click()
  await expect(place(page)).toContainText('Nenhum outro servidor da conta')
  await expect(place(page).getByRole('button', { name: 'Salvar' })).toHaveCount(0)
})

test('the key of the copies is shown only to who asks for it', async ({ page }) => {
  await open(page)
  await expect(copies(page)).toContainText('Vai para Loja')
  await expect(page.getByText('exemplo0-exemplo1')).toHaveCount(0)
  await copies(page).getByRole('button', { name: 'Ver a chave das cópias' }).click()
  const shown = dialog(page, 'Chave das cópias')
  await expect(shown).toContainText('exemplo0-exemplo1')
  // The last one is the button of the window; the first is its cross.
  await shown.getByRole('button', { name: 'Fechar' }).last().click()
  await expect(shown).toHaveCount(0)
})

test('keeping the copies of another server is said by its name, and can stop', async ({ page }) => {
  await open(page, '&copies=kept')
  await expect(copies(page)).toContainText('Guarda a cópia de Estudio')
  await copies(page).getByRole('button', { name: 'Parar de receber' }).click()
  await expect(copies(page)).not.toContainText('Guarda a cópia de Estudio')
})

test('a server that was reinstalled is used only once its owner confirms it', async ({ page }) => {
  await open(page, '&copies=replaced&places=several')
  await copies(page).getByRole('button', { name: 'Escolher outro servidor' }).click()
  await place(page).getByRole('button', { name: 'Salvar' }).click()
  await expect(place(page).getByRole('alert')).toContainText('não é o mesmo servidor')
  const confirm = place(page).getByRole('button', { name: 'Confirmar este servidor' })
  await confirm.click()
  const asked = dialog(page, 'Confirmar este servidor')
  await expect(asked).toContainText('reinstalado ou trocado')
  await asked.getByRole('button', { name: 'Cancelar' }).click()
  await expect(asked).toHaveCount(0)
  await expect(place(page)).toContainText('não é o mesmo servidor')

  await confirm.click()
  await asked.getByRole('button', { name: 'Confirmar este servidor' }).click()
  await expect(place(page)).toHaveCount(0)
  await expect(copies(page)).toContainText('Vai para')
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
