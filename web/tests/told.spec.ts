import { expect, test, type Page } from '@playwright/test'

const card = (page: Page) => page.getByRole('region', { name: 'Posso enviar?' })

async function open(page: Page) {
  await page.goto('/?scene=told#/conversas/botas')
  await expect(card(page)).toContainText('Para Marina (marina@exemplo.com):')
}

test('the messages ready are rewritten and then sent with one yes', async ({ page }) => {
  await open(page)
  await card(page).getByRole('button', { name: 'Mudar', exact: true }).click()
  const marina = card(page).getByRole('textbox', { name: 'Marina' })
  await expect(marina).toBeFocused()
  // Nothing is sent while a message is being rewritten.
  await expect(card(page).getByRole('button', { name: 'Enviar', exact: true })).toHaveCount(0)
  await marina.fill('Oi, Marina! Chegou a sua bota.')
  await card(page).getByRole('button', { name: 'Salvar', exact: true }).click()

  await expect(card(page)).toContainText('Oi, Marina! Chegou a sua bota.')
  await expect(card(page).getByRole('button', { name: 'Mudar', exact: true })).toBeFocused()
  await card(page).getByRole('button', { name: 'Enviar', exact: true }).click()
  await expect(page.getByText('Enviado')).toBeVisible()
})

test('who waits is read in the notes of the bot and taken off the list', async ({ page }) => {
  await page.goto('/?scene=told#/memoria/notas/nina')
  const list = page.getByRole('region', { name: 'Quem está esperando' })
  await expect(list.getByRole('listitem')).toHaveCount(2)
  await list.getByRole('listitem').filter({ hasText: 'Marina' }).getByRole('button', { name: 'Tirar da lista' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Apagar', exact: true }).click()
  await expect(list.getByRole('listitem')).toHaveCount(1)
})
