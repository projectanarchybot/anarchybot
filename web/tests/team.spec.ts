import { expect, test, type Page } from '@playwright/test'
import { problemsOf } from './problems'

const chart = async (page: Page) => {
  await page.goto('/?scene=still#/agentes/organograma')
  await expect(page.getByRole('switch', { name: /Repassa trabalho/ })).toBeChecked()
}

const card = (page: Page, agent: string) => page.getByRole('button', { name: new RegExp(`^${agent} `), pressed: false })

test('the chart says who can ask whom, and is changed with the keyboard', async ({ page }) => {
  const problems = problemsOf(page)
  await chart(page)
  await expect(page.getByRole('button', { name: /^Nina .*Pode acionar Ivo, Tobias e Dora/ })).toBeVisible()
  await expect(page.getByText('Conferir se o valor muda antes de pagar')).toBeVisible()

  await page.getByRole('switch', { name: 'Dora' }).press('Space')
  await expect(page.getByRole('button', { name: /^Nina .*Pode acionar Ivo e Tobias/ })).toBeVisible()

  await card(page, 'Ivo').press('Enter')
  await expect(page.getByText('Responde a Nina')).toBeVisible()
  await expect(page.getByRole('switch', { name: /Repassa trabalho/ })).not.toBeChecked()

  await page.getByRole('radio', { name: 'Lista' }).check()
  await expect(page.getByRole('textbox', { name: 'Nome' })).toHaveValue('Nina')
  await expect(page.getByRole('switch', { name: 'Dora' })).not.toBeChecked()
  expect(problems).toEqual([])
})

test('a proposed team is edited and only exists once accepted', async ({ page }) => {
  await chart(page)
  await page.getByRole('button', { name: 'Montar uma equipe' }).click()
  const dialog = page.getByRole('dialog', { name: 'Montar uma equipe' })
  await dialog.getByRole('textbox', { name: 'O que a equipe precisa fazer' }).fill('Cuidar do pagamento')

  await dialog.getByRole('button', { name: 'Propor equipe' }).click()
  await dialog.getByRole('button', { name: 'Parar' }).click()
  await expect(dialog.getByRole('button', { name: 'Propor equipe' })).toBeEnabled()

  await dialog.getByRole('button', { name: 'Propor equipe' }).click()
  await dialog.getByRole('textbox', { name: 'Nome' }).first().fill('Nina')
  await dialog.getByRole('button', { name: 'Criar 2 bots' }).click()
  await expect(dialog.getByText('Outro bot já usa este nome.')).toBeVisible()
  await expect(page.getByRole('button', { name: /^Beto/ })).toHaveCount(0)

  await dialog.getByRole('textbox', { name: 'Nome' }).first().fill('Lia')
  await dialog.getByRole('button', { name: 'Criar 2 bots' }).click()
  await expect(dialog).toBeHidden()
  await expect(page.getByRole('button', { name: /^Beto/ })).toBeVisible()
})

test('a conversation says who asked whom', async ({ page }) => {
  await page.goto('/?scene=team#/conversas')
  await expect(page.getByText('A pedido de Nina: Conferir se o valor muda antes de pagar')).toBeVisible()
  await expect(page.getByText('No lugar de Tobias, que não pôde responder')).toBeVisible()
  await expect(page.getByText('Aguardando Ivo').first()).toBeVisible()
})
