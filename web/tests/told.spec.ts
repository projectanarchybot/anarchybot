import { expect, test, type Page } from '@playwright/test'

const card = (page: Page) => page.getByRole('region', { name: 'Posso enviar?' })

async function open(page: Page) {
  await page.goto('/?scene=told#/conversa/botas')
  await expect(card(page)).toContainText('Para Marina (marina@exemplo.com):')
}

test('the messages ready are rewritten and then sent with one yes', async ({ page }) => {
  await open(page)
  await card(page).getByRole('button', { name: 'Mudar', exact: true }).click()
  const marina = card(page).getByRole('textbox', { name: 'Marina' })
  await expect(marina).toBeFocused()
  // Nothing is sent while a message is being rewritten.
  await expect(card(page).getByRole('button', { name: 'Enviar', exact: true })).toHaveCount(0)
  await marina.fill('Olá, Marina. A sua bota chegou.')
  await card(page).getByRole('button', { name: 'Salvar', exact: true }).click()

  await expect(card(page)).toContainText('Olá, Marina. A sua bota chegou.')
  await expect(card(page).getByRole('button', { name: 'Mudar', exact: true })).toBeFocused()
  await card(page).getByRole('button', { name: 'Enviar', exact: true }).click()
  // The history says what was allowed in the words of a person.
  await expect(page.getByText('Autorizado: Mensagens a quem esperava')).toBeVisible()
})

test('who waits is read in the notes of the bot and taken off the list', async ({ page }) => {
  await page.goto('/?scene=told#/memoria/notas/nina')
  const list = page.getByRole('region', { name: 'Quem está esperando' })
  await expect(list.getByRole('listitem')).toHaveCount(2)
  await list.getByRole('listitem').filter({ hasText: 'Marina' }).getByRole('button', { name: 'Remover da lista' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Apagar', exact: true }).click()
  await expect(list.getByRole('listitem')).toHaveCount(1)
})
