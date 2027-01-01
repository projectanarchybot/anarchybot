import { expect, test, type Page } from '@playwright/test'
import { offersOnlyToHandIn } from './listedOnly'
import { faultless, problemsOf } from './problems'

const team = (page: Page) => page.getByRole('region', { name: 'Quem participa' })

test('who asked for a task sends a delivery back and lists one more', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=crew#/quadro/festa/partes')
  await expect(team(page).getByText('Marina, Bia e Dora')).toBeVisible()

  const delivered = page.getByRole('region', { name: 'Bia entregou' })
  await expect(delivered.getByText('convidados.xlsx')).toBeVisible()
  await delivered.getByRole('button', { name: 'Pedir ajuste' }).click()
  const asking = page.getByRole('dialog', { name: 'O que mudar' })
  await asking.getByRole('textbox').fill('Falta a Carla')
  await asking.getByRole('button', { name: 'Pedir ajuste' }).click()
  await expect(delivered).toBeHidden()

  await team(page).getByRole('button', { name: 'Adicionar', exact: true }).click()
  await page.getByRole('button', { name: 'Théo', exact: true }).click()
  await expect(team(page).getByText('Marina, Bia, Dora e Théo')).toBeVisible()
  await faultless(page, problems)
})

test('with more than one on a task, "Quem faz" is who answers for it', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=crew#/quadro/festa/partes')
  const who = page.getByRole('combobox', { name: 'Quem faz' })
  await expect(who).toHaveValue('owner')
  await who.selectOption({ label: 'Bia' })
  await expect(who).toHaveValue('bia')
  await expect(team(page).getByRole('button', { name: 'Bia, responde por ela' })).toBeVisible()
  await faultless(page, problems)
})

test('who opened a link that asks is let in', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=crew#/configuracoes/pessoas')
  const request = page.getByRole('region', { name: 'Carla solicita acesso' })
  await request.getByRole('button', { name: 'Liberar acesso' }).click()
  await expect(request).toBeHidden()
  await faultless(page, problems)
})

test('each person has their use and their limit', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=crew#/uso')
  const use = page.getByRole('region').filter({ has: page.getByRole('button', { name: 'Mudar limites' }) })
  await expect(use.getByRole('listitem')).toHaveCount(3)
  await use.getByRole('button', { name: 'Mudar limites' }).click()
  const limits = page.getByRole('dialog')
  await limits.getByRole('spinbutton', { name: /de Bia/ }).fill('30')
  await limits.getByRole('button', { name: 'Salvar' }).click()
  await expect(use.getByText(/de 30/)).toBeVisible()
  await faultless(page, problems)
})

test('who waits for a yes is shown only that it waits', async ({ page }) => {
  await page.goto('/?scene=waiting#/')
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
  await expect(page.getByRole('navigation')).toHaveCount(0)
})

test('a no, or no answer in time, is said on the screen that waited', async ({ page }) => {
  await page.route('**/session', (route) => route.fulfill({ status: 401 }))
  await page.goto('/?scene=waiting#/')
  // The page asks every few seconds whether somebody answered.
  await expect(page.getByRole('heading', { name: 'A solicitação foi encerrada' })).toBeVisible({ timeout: 15_000 })
})

test('who was only added to a task is given nothing that would be refused', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=crew#/quadro/feira/partes')
  await offersOnlyToHandIn(page)
  // One's own face offers to leave; another's offers nothing.
  await expect(team(page).getByRole('button', { name: 'Marina', exact: true })).toBeVisible()
  await expect(team(page).getByRole('button', { name: /^Bia/ })).toHaveCount(0)

  // On the board, the card only opens the task.
  await page.getByRole('button', { name: 'Feira de ciências', exact: true }).click()
  await expect(page.getByRole('button', { name: 'Pressa e partes' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Começar' })).toBeHidden()
  await faultless(page, problems)
})

test('a person and a bot are drawn the same size in "Quem faz" and among who takes part', async ({ page }) => {
  await page.goto('/?scene=crew#/quadro/festa/partes')
  const who = page.getByRole('combobox', { name: 'Quem faz' })
  // The face comes first in the field of the choice.
  const face = who.locator('..').locator('[aria-hidden="true"]').first()
  for (const name of ['Bia', 'Dora']) {
    await who.selectOption({ label: name })
    await expect(face).toHaveCSS('width', '32px')
  }
  for (const name of ['Marina', 'Bia', 'Dora']) {
    const drawn = team(page).getByRole('button', { name: new RegExp(`^${name}`) }).locator('[aria-hidden="true"]').first()
    await expect(drawn).toHaveCSS('width', '36px')
  }
})
