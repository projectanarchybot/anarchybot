import { expect, test, type Page } from '@playwright/test'
import { faultless, problemsOf } from './problems'

const team = (page: Page) => page.getByRole('region', { name: 'Quem participa' })

test('who asked for a task sends a delivery back and lists one more', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=crew#/quadro/festa/partes')
  await expect(team(page).getByText('Marina, Bia e Dora')).toBeVisible()

  const delivered = page.getByRole('region', { name: 'Bia entregou' })
  await expect(delivered.getByText('convidados.xlsx')).toBeVisible()
  await delivered.getByRole('button', { name: 'Pedir ajuste' }).click()
  const asking = page.getByRole('dialog', { name: 'O que precisa mudar?' })
  await asking.getByRole('textbox').fill('Falta a Carla')
  await asking.getByRole('button', { name: 'Pedir ajuste' }).click()
  await expect(delivered).toBeHidden()

  await team(page).getByRole('button', { name: 'Juntar', exact: true }).click()
  await page.getByRole('button', { name: 'Théo', exact: true }).click()
  await expect(team(page).getByText('Marina, Bia, Dora e Théo')).toBeVisible()
  await faultless(page, problems)
})

test('who opened a link that asks is let in or turned away', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=crew#/configuracoes/pessoas')
  const request = page.getByRole('region', { name: 'Carla quer entrar' })
  await request.getByRole('button', { name: 'Deixar entrar' }).click()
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
