import { expect, test, type Page } from '@playwright/test'
import type { Conversation, Message } from '../src/lib/protocol'
import { Server } from './imitated'
import { HOTEL, jumpList, said, showTrip, TALL, trip } from './longScene'
import { composer, say } from './steer'

async function open(page: Page, conversation: Conversation): Promise<Server> {
  const server = await Server.on(page)
  await page.goto('/#/conversa/c1')
  await server.welcome()
  await showTrip(server, page, conversation)
  return server
}

const recap = (page: Page) => page.getByRole('region', { name: 'Onde paramos, há 6 dias' })
const offer = (page: Page) => page.getByRole('region', { name: 'Isto parece outro assunto' })
const scroller = (page: Page) => page.locator('[data-scroller]')

/** Many short messages, the newest last. */
const many = (count: number): Message[] =>
  Array.from({ length: count }, (_, i) => said(`m${i}`, `Recado número ${i}.`, Date.now() - (count - i) * 1000, i % 2 ? 'nina' : undefined))

test('where one stopped is shown until the first message goes', async ({ page }) => {
  await open(page, trip())
  await expect(recap(page)).toContainText(HOTEL)
  await say(page, 'Voltei')
  await expect(recap(page)).toHaveCount(0)
})

test('a tall answer is folded, and what is opened stays open', async ({ page }) => {
  await open(page, trip())
  await expect(page.getByText('Trecho 70 do caminho.')).toBeHidden()
  await expect(page.getByText('mais 2 páginas')).toBeVisible()
  await page.getByRole('button', { name: 'Ver tudo' }).press('Enter')
  await expect(page.getByText('Trecho 70 do caminho.')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Ver tudo' })).toHaveCount(0)
})

test('the newest answer is shown whole, tall as it is', async ({ page }) => {
  const conversation = trip()
  await open(page, { ...conversation, recap: undefined, messages: conversation.messages.slice(0, 2) })
  await expect(page.getByText('Trecho 70 do caminho.')).toBeAttached()
  await expect(page.getByRole('button', { name: 'Ver tudo' })).toHaveCount(0)
})

test('jumping from the menu takes the focus to the message, by the keyboard', async ({ page }) => {
  const server = await open(page, trip())
  await jumpList(server, page)
  await page.keyboard.press('Tab')
  await page.keyboard.press('Enter')
  await expect(page.locator('#message-q1')).toBeFocused()
})

test('a message of another subject is kept here or taken apart, only when asked', async ({ page }) => {
  const server = await open(page, trip())
  server.tell({ type: 'offer', conversationId: 'c1', messageId: 'q2', state: 'open' })
  await expect(offer(page)).toContainText('Leva só o que importa')
  await offer(page).getByRole('button', { name: 'Continuar aqui' }).press('Enter')
  expect(await server.reply('keepHere')).toMatchObject({ conversationId: 'c1', messageId: 'q2' })
  await expect(composer(page)).toBeFocused()
  server.tell({ type: 'offer', conversationId: 'c1', messageId: 'q2', state: 'kept' })
  await expect(offer(page)).toHaveCount(0)

  server.tell({ type: 'offer', conversationId: 'c1', messageId: 'q2', state: 'open' })
  await offer(page).getByRole('button', { name: 'Separar' }).press('Enter')
  const asked = await server.reply('separate')
  expect(asked).toMatchObject({ conversationId: 'c1', messageId: 'q2' })
  await expect(page).toHaveURL(new RegExp(`#/conversa/${asked.newConversationId}$`))
})

test('a conversation separated from another says where it came from', async ({ page }) => {
  await open(page, trip(Date.now(), { recap: undefined, from: { id: 'c9', title: 'Viagem para Recife' } }))
  await expect(page.getByRole('link', { name: 'Viagem para Recife' })).toHaveAttribute('href', '#/conversa/c9')
})

test('of a long conversation only what is near is drawn, and the rest is still found and reached', async ({ page }) => {
  const server = await open(page, { ...trip(), recap: undefined, messages: many(200) })
  const far = page.locator('#message-m0')
  await expect(scroller(page)).toHaveAttribute('data-long', '')
  expect(await far.evaluate((row) => getComputedStyle(row).contentVisibility)).toBe('auto')
  // As the search of the browser does.
  expect(await page.evaluate(() => (window as unknown as { find(text: string): boolean }).find('Recado número 3.'))).toBe(true)

  await page.getByRole('button', { name: 'Mais opções' }).press('Enter')
  await page.getByRole('button', { name: 'Pular na conversa' }).press('Enter')
  await server.reply('topics', { topics: [{ messageId: 'm0', at: Date.now(), text: 'O começo' }] })
  await page.getByRole('button', { name: /O começo/ }).press('Enter')
  await expect(far).toBeFocused()
  await expect(far).toBeInViewport()
})

test('what is read in the middle stays in place while a long answer is written', async ({ page }) => {
  const server = await open(page, { ...trip(), recap: undefined, messages: many(120) })
  await scroller(page).evaluate((list) => (list.scrollTop = list.scrollHeight / 2))
  const top = () =>
    page.evaluate(() => {
      const list = document.querySelector('[data-scroller]')!
      const edge = list.getBoundingClientRect().top
      const read = [...list.querySelectorAll('article')].find((row) => row.getBoundingClientRect().top >= edge)!
      return { id: read.id, at: Math.round(read.getBoundingClientRect().top - edge) }
    })
  await expect.poll(async () => (await top()).id).not.toBe('message-m0')
  // The rows that came near take their own height a moment later: what is read is where it rests.
  let read = await top()
  await expect
    .poll(async () => {
      const before = read
      read = await top()
      return read.id === before.id && read.at === before.at
    })
    .toBe(true)
  server.tell({ type: 'message', conversationId: 'c1', message: { id: 'r1', agentId: 'nina', at: Date.now(), text: '', open: true } })
  server.tell({ type: 'text', conversationId: 'c1', messageId: 'r1', text: TALL })
  server.tell({ type: 'closed', conversationId: 'c1', messageId: 'r1' })
  await expect(page.getByText('Trecho 70 do caminho.')).toBeAttached()
  expect(await top()).toEqual(read)
})

test('at rest at the end the oldest of very many are let go, and come back by scrolling up', async ({ page }) => {
  const server = await open(page, { ...trip(), recap: undefined, messages: many(320) })
  await expect(page.locator('article')).toHaveCount(100, { timeout: 15_000 })
  await scroller(page).evaluate((list) => (list.scrollTop = 0))
  await server.next('older')
})
