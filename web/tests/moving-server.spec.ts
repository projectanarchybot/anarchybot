import { expect, test, type Page } from '@playwright/test'
import { problemsOf } from './problems'
import { ADDRESS } from './regions'
const card = (page: Page) => page.getByRole('region', { name: 'Seus servidores' })
const dialog = (page: Page, name: string) => page.getByRole('dialog', { name })

async function open(page: Page) {
  await page.goto('/?scene=still&places=several#/configuracoes/servidores')
  await expect(card(page)).toContainText('Loja')
}


test('the servers of the account are listed, the one that is off with since when', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page)
  await expect(card(page)).toContainText('Versão 0.9.0')
  await expect(card(page)).toContainText('Fora desde')
  await expect(card(page).getByRole('button', { name: 'Abrir', exact: true })).toHaveCount(2)
  expect(problems).toEqual([])
})

test('a server is told by its name, never by where it is', async ({ page }) => {
  await open(page)
  await expect(card(page)).not.toContainText(ADDRESS)
  await card(page).getByRole('button', { name: 'Mudar de máquina' }).click()
  const asked = dialog(page, 'Mudar de máquina')
  await expect(asked).toContainText('Vazio, com')
  await asked.getByRole('button', { name: 'Mudar o destino' }).click()
  await expect(asked).toContainText('Estudio')
  await expect(asked).not.toContainText(ADDRESS)
})

test('everything moves to an empty server with one yes, and comes back', async ({ page }) => {
  const problems = problemsOf(page)
  await open(page)
  await card(page).getByRole('button', { name: 'Mudar de máquina' }).click()
  const asked = dialog(page, 'Mudar de máquina')
  await expect(asked).toContainText('Para: Loja')
  await expect(asked).toContainText('Vazio, com 60 GB livres')
  await expect(asked.getByRole('textbox')).toHaveCount(0)
  await asked.getByRole('button', { name: 'Mudar', exact: true }).click()
  await expect(asked).toBeHidden()
  await expect(card(page)).toContainText('Tudo está em Loja')
  await expect(card(page).getByRole('button', { name: 'Abrir Loja' })).toBeVisible()
  await card(page).getByRole('button', { name: 'Voltar para este servidor' }).click()
  await expect(card(page).getByRole('button', { name: 'Mudar de máquina' })).toBeVisible()
  expect(problems).toEqual([])
})

test('a server in use is written over only after saying so', async ({ page }) => {
  await open(page)
  await card(page).getByRole('button', { name: 'Mudar de máquina' }).click()
  const asked = dialog(page, 'Mudar de máquina')
  await asked.getByRole('button', { name: 'Mudar o destino' }).click()
  await asked.getByRole('button', { name: /^Estudio/ }).click()
  await expect(asked).toContainText('Já em uso')
  await expect(asked.getByRole('button', { name: 'Mudar', exact: true })).toHaveCount(0)
  await asked.getByRole('checkbox', { name: /Substituir tudo/ }).check()
  await expect(asked.getByRole('button', { name: 'Mudar', exact: true })).toBeVisible()
})

test('the line for a new server is the one thing to copy', async ({ page }) => {
  await open(page)
  await card(page).getByRole('button', { name: 'Colocar num servidor novo' }).click()
  const asked = dialog(page, 'Colocar num servidor novo')
  await expect(asked.getByRole('textbox')).toHaveValue(/--server --join ABCD-1234 --yes$/)
  await expect(asked).toContainText('Vale uma vez, por 10 minutos')
})
