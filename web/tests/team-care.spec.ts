import { expect, test, type Page } from '@playwright/test'
import { botList, contacts, itemOf, openMore } from './arranged'
import { problemsOf } from './problems'

const more = (page: Page) => page.getByRole('button', { name: 'Mais sobre seus bots' })

/** An item of the menu of the bots: the mission has a button of the same name. */
const fromMenu = (page: Page, name: string) => contacts(page).getByRole('button', { name, exact: true })

async function home(page: Page, address = '#/conversa/mudanca') {
  await page.goto(`/?scene=care${address}`)
  await expect(botList(page)).toBeVisible()
}

test('bots are paused until an hour and go on', async ({ page }) => {
  const problems = problemsOf(page)
  await home(page)
  await more(page).click()
  await fromMenu(page, 'Pausar').click()
  const dialog = page.getByRole('dialog', { name: 'Pausar quem?' })
  await expect(dialog.getByRole('combobox', { name: 'Até' })).toHaveValue('tomorrow')
  await dialog.getByRole('button', { name: 'Pausar', exact: true }).click()
  await expect(dialog).toHaveCount(0)
  await expect(botList(page)).toContainText('Em pausa, volta')

  await more(page).click()
  await fromMenu(page, 'Retomar todos').click()
  await expect(botList(page)).not.toContainText('Em pausa')
  expect(problems).toEqual([])
})

test('a hidden bot is out of the list until it is shown, and one is hidden from its line', async ({ page }) => {
  const problems = problemsOf(page)
  await home(page)
  await expect(page.getByText('2 bots escondidos')).toBeVisible()
  await expect(botList(page)).not.toContainText('Tobias')

  await page.getByRole('button', { name: /^Mostrar: / }).click()
  await expect(botList(page)).toContainText('Tobias')
  await expect(page.getByText('2 bots escondidos')).toHaveCount(0)

  await openMore(page, botList(page), 'Rui')
  await itemOf(page, 'Esconder da lista').click()
  await expect(botList(page)).not.toContainText('Rui')
  await expect(page.getByText('1 bot escondido')).toBeVisible()
  expect(problems).toEqual([])
})

test('retiring asks who keeps the routines, and there is a way back', async ({ page }) => {
  const problems = problemsOf(page)
  await home(page, '#/agentes/dora')
  await page.getByRole('button', { name: 'Mais', exact: true }).click()
  await itemOf(page, 'Aposentar').click()
  const dialog = page.getByRole('dialog', { name: 'Aposentar Dora?' })
  await expect(dialog).toContainText('Quem cuida das 2 rotinas?')
  await dialog.getByRole('radio', { name: /Ninguém/ }).check()
  await dialog.getByRole('button', { name: 'Aposentar', exact: true }).click()

  await expect(page.getByText('1 bot aposentado')).toBeVisible()
  await page.getByRole('button', { name: 'Trazer de volta: Dora' }).click()
  await expect(botList(page)).toContainText('Dora')
  await expect(page.getByText('1 bot aposentado')).toHaveCount(0)
  expect(problems).toEqual([])
})

test('a mission shows its plan, is held and goes on', async ({ page }) => {
  const problems = problemsOf(page)
  await home(page)
  const mission = page.getByRole('region', { name: 'Missão: Mudar de casa' })
  await expect(mission.getByRole('status')).toHaveText('Espera uma decisão sua')
  await expect(mission.getByRole('listitem')).toHaveCount(5)
  await expect(mission.locator('[aria-current="step"]')).toContainText('Sua vez')

  await mission.getByRole('button', { name: 'Pausar' }).click()
  await expect(mission.getByRole('status')).toHaveText('Em pausa')
  await mission.getByRole('button', { name: 'Continuar' }).click()
  await expect(mission.getByRole('status')).toHaveText('Espera uma decisão sua')
  expect(problems).toEqual([])
})

test('why is answered with the record and what can be done', async ({ page }) => {
  const problems = problemsOf(page)
  await home(page, '#/conversa/promocoes')
  await expect(page.getByText('Arquiva o que é propaganda')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Abrir: Promoções' })).toBeVisible()
  await page.getByRole('button', { name: 'Não faça mais' }).click()
  await expect(page.getByRole('status').filter({ hasText: 'Desligado' })).toBeVisible()
  expect(problems).toEqual([])
})

test('several are changed at once, and nothing is chosen at first', async ({ page }) => {
  const problems = problemsOf(page)
  await home(page)
  await more(page).click()
  await fromMenu(page, 'Mudar vários').click()
  const dialog = page.getByRole('dialog', { name: 'Mudar vários' })
  await expect(dialog.getByRole('status')).toHaveText('0 escolhidos')
  await dialog.getByRole('checkbox', { name: 'Ivo' }).check()
  await dialog.getByRole('checkbox', { name: 'Dora' }).check()
  await expect(dialog.getByRole('status')).toHaveText('2 escolhidos')
  await dialog.getByRole('button', { name: 'Horário' }).click()
  await dialog.getByRole('button', { name: 'Mudar', exact: true }).click()
  await expect(dialog.getByRole('status').last()).toBeVisible()
  expect(problems).toEqual([])
})
