import { expect, test } from '@playwright/test'
import { fillPaying, payDialog, receipt, trustCard } from './paying'

const OFF = 'Desativado. Pagar é sempre com você'
const ON = 'Até R$ 300 por compra e R$ 500 por dia'
const BOT = '/?scene=paid#/agentes/rui'

for (const [name, size] of [
  ['on a computer', undefined],
  ['on a phone', { width: 390, height: 844 }],
] as const) {
  test(`paying alone is turned on, seen after a purchase and taken back, ${name}`, async ({ page }) => {
    if (size) await page.setViewportSize(size)
    await page.goto(BOT)
    await expect(trustCard(page).getByText(OFF)).toBeVisible()
    await fillPaying(page)
    await payDialog(page).getByRole('button', { name: 'Salvar' }).click()
    await expect(payDialog(page)).toHaveCount(0)
    await expect(trustCard(page).getByText(ON)).toBeVisible()

    await page.goto('/?scene=paid#/conversa/racao')
    await expect(receipt(page)).toContainText('Ração do Bidu, em mercado.exemplo.com. Hoje ainda cabem R$ 315,10')
    await receipt(page).getByRole('button', { name: 'Parar de pagar sozinho' }).click()
    await expect(receipt(page).getByRole('status')).toHaveText(OFF)

    await page.goto(BOT)
    await expect(trustCard(page).getByText(OFF)).toBeVisible()
  })
}

test('the switch of the row turns it off at once, and an amount left out keeps the dialog', async ({ page }) => {
  await page.goto(BOT)
  await fillPaying(page)
  await payDialog(page).getByRole('textbox', { name: 'Por dia' }).fill('')
  await payDialog(page).getByRole('button', { name: 'Salvar' }).click()
  await expect(payDialog(page)).toBeVisible()
  await payDialog(page).getByRole('textbox', { name: 'Por dia' }).fill('500')
  await payDialog(page).getByRole('button', { name: 'Salvar' }).click()
  await expect(trustCard(page).getByText(ON)).toBeVisible()

  await trustCard(page).getByRole('switch', { name: 'Pagar sozinho' }).click()
  await expect(trustCard(page).getByText(OFF)).toBeVisible()
  await expect(trustCard(page).getByRole('switch', { name: 'Pagar sozinho' })).toHaveCount(0)
})

test('a purchase among what the bots did can be looked at and stops the next ones', async ({ page }) => {
  await page.goto('/?scene=paid#/configuracoes/permissoes')
  const bought = page.getByRole('listitem', { name: 'Pagou R$ 184,90 · mercado.exemplo.com' })
  await bought.getByRole('button').click()
  await page.getByRole('button', { name: 'Parar de pagar sozinho' }).click()
  await expect(bought).toContainText('pagar sozinho desativado')
  await bought.getByRole('button').click()
  await expect(page.getByRole('button', { name: 'Parar de pagar sozinho' })).toHaveCount(0)
  await page.getByRole('button', { name: 'Ver a compra' }).click()
  await expect(receipt(page)).toBeVisible()
})
