import { expect, test, type Page } from '@playwright/test'
import { openConversation, showCart } from './imitated'
import { composer, sayRefused } from './steer'
import { chooseIn, messageOf } from './talk'

test.use({ permissions: ['clipboard-read', 'clipboard-write'] })

const notSent = (page: Page) => page.getByRole('alert')

test('a message not sent survives a reload and goes again with its own id', async ({ page }) => {
  const server = await openConversation(page)
  const first = await sayRefused(server, page, 'Veja o carrinho')

  await page.reload()
  await server.welcome()
  await showCart(server, page)
  await expect(notSent(page)).toHaveText('Não foi enviado. Isso não existe mais.')
  await page.getByRole('button', { name: 'Tentar novamente' }).click()
  const again = await server.reply('send')
  expect(again.message.id).toBe(first.message.id)
  await expect(notSent(page)).toHaveCount(0)
})

test('a message not sent can be taken out for good', async ({ page }) => {
  const server = await openConversation(page)
  await sayRefused(server, page, 'Deixa pra lá')
  await page.getByRole('button', { name: 'Remover' }).click()
  await expect(page.getByText('Deixa pra lá')).toHaveCount(0)

  await page.reload()
  await server.welcome()
  await showCart(server, page)
  await expect(notSent(page)).toHaveCount(0)
})

test('a list goes on in the next line, and one key takes back what the box did', async ({ page }) => {
  await openConversation(page)
  const field = composer(page)
  await field.pressSequentially('- pão')
  await field.press('Shift+Enter')
  await expect(field).toHaveValue('- pão\n- ')
  await field.pressSequentially('leite')
  await field.press('Shift+Enter')
  await expect(field).toHaveValue('- pão\n- leite\n- ')
  // A line with only its mark ends the list.
  await field.press('Shift+Enter')
  await expect(field).toHaveValue('- pão\n- leite\n')

  await field.fill('')
  await field.pressSequentially('1. ovos')
  await field.press('Shift+Enter')
  await expect(field).toHaveValue('1. ovos\n2. ')
  await field.press('Backspace')
  await expect(field).toHaveValue('1. ovos\n')
})

test('an address pasted over words makes them a link', async ({ page }) => {
  await openConversation(page)
  const field = composer(page)
  await field.fill('veja o site')
  await field.evaluate((box: HTMLTextAreaElement) => box.setSelectionRange(7, 11))
  await page.evaluate(() => navigator.clipboard.writeText('https://exemplo.com/x'))
  await field.press('ControlOrMeta+v')
  await expect(field).toHaveValue('veja o [site](https://exemplo.com/x)')
  await field.press('Backspace')
  await expect(field).toHaveValue('veja o https://exemplo.com/x')
})

test('the way back to the end counts what came meanwhile', async ({ page }) => {
  const server = await openConversation(page)
  const came = (id: string) => server.tell({ type: 'message', conversationId: 'c1', message: { id, agentId: 'nina', at: Date.now(), text: `Passo ${id}.` } })
  for (let number = 1; number <= 40; number++) came(`m${number}`)
  await expect(page.getByText('Passo m40.')).toBeInViewport()
  await page.locator('[data-scroller]').hover()
  await page.mouse.wheel(0, -2000)
  const toEnd = page.getByRole('button', { name: 'Ir para o fim' })
  await expect(toEnd).toBeVisible()

  came('n1')
  came('n2')
  await expect(toEnd).toContainText('2 mensagens novas')
})

test('an e-mail waiting to be sent takes a thumbs up, and nothing else, from the menu of its message', async ({ page }) => {
  const server = await openConversation(page)
  server.tell({ type: 'message', conversationId: 'c1', message: { id: 'r1', agentId: 'nina', at: Date.now(), text: '', open: true } })
  server.tell({ type: 'approval', conversationId: 'c1', messageId: 'r1', approval: { id: 'a1', kind: 'tool', target: 'mail_send', expiresAt: Date.now() + 600_000 } })
  await chooseIn(page, messageOf(page, 'r1'), 'Reagir com 👍')
  expect(await server.next('react')).toMatchObject({ messageId: 'r1', sign: '👍' })
  await messageOf(page, 'r1').getByRole('button', { name: 'Opções da mensagem' }).click()
  await expect(page.getByRole('button', { name: 'Responder a esta' })).toHaveCount(0)
})
