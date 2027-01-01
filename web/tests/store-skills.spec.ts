/** The skills of the store: apart from those of the house, none added until it is put for some bot. */

import { expect, test, type Page } from '@playwright/test'
import { atDrawingHour } from './drawingDay'
import { photographed } from './photos'
import { problemsOf } from './problems'
import { dialog } from './regions'

const open = async (page: Page) => {
  await atDrawingHour(page)
  await page.goto('/?scene=store#/prontos/habilidades')
  await expect(page.getByRole('heading', { level: 2, name: 'Da loja, feitas por nós' })).toBeVisible()
}

photographed('the skills have those of the house and those of the store', 'store-skills', async (page) => {
  await open(page)
  await expect(page.getByRole('heading', { level: 2, name: 'Neste servidor' })).toBeVisible()
})

test('all twenty are seen, and one is added for the bot chosen, from the keyboard', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page)
  const add = page.getByRole('button', { name: /^Adicionar / })
  await expect(add).toHaveCount(5)
  await page.getByRole('button', { name: 'Ver tudo: Da loja, feitas por nós' }).press('Enter')
  await expect(add).toHaveCount(20)

  await page.getByRole('button', { name: 'Adicionar Resumo da manhã' }).press('Enter')
  const asked = dialog(page, 'Resumo da manhã')
  await expect(asked.getByRole('button', { name: 'Adicionar', exact: true })).toBeDisabled()
  await asked.getByRole('switch', { name: /Nina/ }).press('Space')
  await asked.getByRole('button', { name: 'Adicionar', exact: true }).click()

  await expect(asked).toHaveCount(0)
  await expect(add).toHaveCount(19)
  await expect(page.getByRole('main').getByText('Você já tem')).toBeVisible()
  expect(problems).toEqual([])
})
