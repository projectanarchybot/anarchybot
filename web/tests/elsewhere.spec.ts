import { expect, test, type Page } from '@playwright/test'
import { atCareHour } from './drawingDay'
import { problemsOf } from './problems'
import { card, dialog } from './regions'
import { composer } from './steer'

async function open(page: Page, state = '') {
  await atCareHour(page)
  await page.goto(`/?scene=still${state}#/configuracoes/fora`)
  await expect(card(page, 'Backup externo')).toBeVisible()
}

const copies = (page: Page) => card(page, 'Backup externo')
// The card is in a window of the same name: the one asked for here is the window without the card.
const place = (page: Page) => dialog(page, 'Backup externo').filter({ hasNot: page.getByRole('region') })

test('a first server is chosen by its name, with nothing typed', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page, '&copies=off&places=several')
  const toggle = copies(page).getByRole('switch', { name: 'Salvar também em outro local' })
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
  await copies(page).getByRole('switch', { name: 'Salvar também em outro local' }).click()
  await expect(place(page)).toContainText('Nenhum outro servidor da conta')
  await expect(place(page).getByRole('button', { name: 'Salvar' })).toHaveCount(0)
})

test('the key of the copies is shown only to who asks for it', async ({ page }) => {
  await open(page)
  await expect(copies(page)).toContainText('Vai para Loja')
  await expect(page.getByText('exemplo0-exemplo1')).toHaveCount(0)
  await copies(page).getByRole('button', { name: 'Ver a chave dos backups' }).click()
  const shown = dialog(page, 'Chave dos backups')
  await expect(shown).toContainText('exemplo0-exemplo1')
  // The last one is the button of the window; the first is its cross.
  await shown.getByRole('button', { name: 'Fechar' }).last().click()
  await expect(shown).toHaveCount(0)
})

test('keeping the copies of another server is said by its name, and can stop', async ({ page }) => {
  await open(page, '&copies=kept')
  await expect(copies(page)).toContainText('Guarda o backup de Estudio')
  await copies(page).getByRole('button', { name: 'Parar de receber' }).click()
  await expect(copies(page)).not.toContainText('Guarda o backup de Estudio')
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
  await page.goto('/?scene=still#/configuracoes/limite')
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

// Catches an empty server that does not offer what another keeps, or that asks for something typed.
test('an empty server offers the backup another keeps, and says where to confirm it', async ({ page }) => {
  const problems = problemsOf(page)
  await atCareHour(page)
  await page.goto('/?scene=nobody&places=linked&copies=there#/')
  const restoring = card(page, 'Restaurar um backup')
  await restoring.getByRole('button', { name: 'Restaurar um backup' }).click()
  const which = dialog(page, 'Restaurar um backup')
  await expect(which.getByLabel('Backup')).toContainText('Reserva')
  await expect(which).toContainText('Guardado em Casa.')
  await expect(which).toContainText('Sem resposta: Estudio.')
  await expect(which.getByRole('textbox')).toHaveCount(0)
  await which.getByRole('button', { name: 'Restaurar' }).click()
  await expect(which).toHaveCount(0)
  await expect(restoring).toContainText('Abra Casa e confirme o envio do backup.')
  await expect(restoring.getByRole('link', { name: 'Abrir Casa' })).toBeVisible()
  await restoring.getByRole('button', { name: 'Cancelar' }).click()
  await expect(restoring.getByRole('button', { name: 'Restaurar um backup' })).toBeVisible()
  expect(problems).toEqual([])
})

test('a refused asking says so and can be tried again', async ({ page }) => {
  await page.goto('/?scene=nobody&places=linked&copies=refused#/')
  const restoring = card(page, 'Restaurar um backup')
  await expect(restoring).toContainText('O envio não foi aceito.')
  await restoring.getByRole('button', { name: 'Tentar novamente' }).click()
  await expect(restoring).toContainText('Abra Casa e confirme')
})

test('the server that keeps a copy asks its owner before it leaves', async ({ page }) => {
  await page.goto('/?scene=still&places=linked&copies=asked#/')
  const asked = dialog(page, 'Pedido de backup')
  await expect(asked).toContainText('O servidor Reserva pede o backup guardado aqui')
  await expect(asked).toContainText('Reserva passará a substituir Loja nos próximos backups.')
  await expect(asked.getByRole('button', { name: 'Sou eu, enviar' })).not.toBeFocused()
  await asked.getByRole('button', { name: 'Não enviar' }).click()
  await expect(asked).toHaveCount(0)
})

// Catches a keeper that takes no asking looking like an account with no backup at all.
test('a keeper with e-mail sign-in off is named, with where to turn it on', async ({ page }) => {
  await atCareHour(page)
  await page.goto('/?scene=nobody&places=linked&copies=closed#/')
  await card(page, 'Restaurar um backup').getByRole('button', { name: 'Restaurar um backup' }).click()
  const which = dialog(page, 'Restaurar um backup')
  await expect(which).toContainText('Loja não aceita o pedido enquanto a entrada por e-mail estiver desativada nele.')
  await expect(which).not.toContainText('Nenhum servidor da sua conta')
  await expect(which.getByRole('link', { name: 'Abrir Loja' })).toHaveAttribute('href', 'https://loja-marina.exemplo.com/#/configuracoes/backup')
})

// Catches a server that keeps a backup nobody can ask for, with no button to change that.
test('a keeper with e-mail sign-in off says so and turns it on by a button', async ({ page }) => {
  await open(page, '&copies=kept&places=unsure')
  await expect(copies(page)).toContainText('A entrada por e-mail está desativada')
  await copies(page).getByRole('button', { name: 'Ativar entrada por e-mail' }).click()
  await expect(copies(page)).not.toContainText('A entrada por e-mail está desativada')
})
