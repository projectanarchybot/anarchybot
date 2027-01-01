import { expect, test, type Page } from '@playwright/test'
import type { Conversation, Message } from '../src/lib/protocol'
import { Server } from './imitated'
import { HOTEL, jumpList, said, showTrip, TALL, trip } from './longScene'
import { composer, painted, say } from './steer'

async function open(page: Page, conversation: Conversation): Promise<Server> {
  const server = await Server.on(page)
  await page.goto('/#/conversa/c1')
  await server.welcome()
  await showTrip(server, page, conversation)
  return server
}

const recap = (page: Page) => page.getByRole('region', { name: 'Última atividade há 6 dias' })
const offer = (page: Page) => page.getByRole('region', { name: 'Isto parece outro assunto' })
const scroller = (page: Page) => page.locator('[data-scroller]')

/** The first message that begins in what is seen, and how far down it is. */
const firstRead = (page: Page) =>
  page.evaluate(() => {
    const list = document.querySelector('[data-scroller]')!
    const edge = list.getBoundingClientRect().top
    const read = [...list.querySelectorAll('article')].find((row) => row.getBoundingClientRect().top >= edge)!
    return { id: read.id, at: Math.round(read.getBoundingClientRect().top - edge) }
  })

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
  await expect.poll(() => far.evaluate((row) => row.checkVisibility({ contentVisibilityAuto: true }))).toBe(false)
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
  const top = () => firstRead(page)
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

const DAY = 24 * 60 * 60 * 1000

/** What is older than `many`, of other days. */
const older = (count: number): Message[] =>
  Array.from({ length: count }, (_, i) => said(`o${i}`, `Antes, o recado ${i}.`, Date.now() - 3 * DAY + i * 1000, i % 2 ? 'nina' : undefined))

test('an older page makes its own messages, and none of what was here again', async ({ page }) => {
  const server = await open(page, { ...trip(), recap: undefined, messages: many(120), hasOlder: true })
  await expect(page.locator('article')).toHaveCount(120)
  await page.evaluate(() => {
    const counted = window as unknown as { made: number }
    counted.made = 0
    new MutationObserver((records) => {
      for (const { addedNodes } of records)
        for (const node of addedNodes) if (node instanceof Element) counted.made += node.matches('article') ? 1 : node.querySelectorAll('article').length
    }).observe(document.querySelector('[data-scroller]')!, { childList: true, subtree: true })
  })
  await scroller(page).evaluate((list) => (list.scrollTop = 0))
  await server.reply('older', { older: { messages: older(100), hasOlder: false } })
  await expect(page.locator('article')).toHaveCount(220)
  expect(await page.evaluate(() => (window as unknown as { made: number }).made)).toBe(100)
})

// Read at the very top, and below all that stands between the first messages.
for (const from of [0, 700]) {
  test(`what is read at ${from} stays in its place as older messages come, whatever stands between them`, async ({ page }) => {
    // A day that turns, a trip to another conversation, a change of model, a call and a recap.
    const messages = many(60).map((one, i) => (i < 4 ? { ...one, at: one.at - DAY } : one))
    const between = (i: number) => messages[i]!.at + 500
    const server = await open(page, {
      ...trip(),
      messages,
      hasOlder: true,
      trips: [{ kind: 'left', conversationId: 'c9', title: 'Viagem', at: between(5), after: 'm5' }],
      modelChanges: [{ agentId: 'nina', model: 'fake', at: between(6) }],
      calls: [{ id: 'call', agentId: 'nina', startedAt: between(7), endedAt: between(7) + 100, summary: 'Combinado o horário.' }],
      recap: { text: HOTEL, at: between(8), after: 'm8' },
    })
    await expect(scroller(page)).toHaveAttribute('data-long', '')
    await scroller(page).evaluate((list, to) => (list.scrollTop = to), from)
    let read = await firstRead(page)
    await expect
      .poll(async () => {
        const before = read
        read = await firstRead(page)
        return read.id === before.id && read.at === before.at
      })
      .toBe(true)
    await server.reply('older', { older: { messages: older(40), hasOlder: false } })
    await expect(page.locator('#message-o0')).toBeAttached()
    const held = () => page.locator(`#${read.id}`).evaluate((row) => Math.round(row.getBoundingClientRect().top - row.closest('[data-scroller]')!.getBoundingClientRect().top))
    await expect.poll(held).toBe(read.at)
  })
}

test('at rest at the end the oldest of very many are let go, and come back by scrolling up', async ({ page }) => {
  const server = await open(page, { ...trip(), recap: undefined, messages: many(320) })
  // They go by whole groups, of fifty: what stays is the hundred kept and the rest of the oldest group of them.
  await expect(page.locator('article')).toHaveCount(120, { timeout: 15_000 })
  await scroller(page).evaluate((list) => (list.scrollTop = 0))
  await server.next('older')
})

test.describe('as the conversation turns long', () => {
  // So that the piece of the program that looks after a long one can be held back.
  test.use({ serviceWorkers: 'block' })

  test('who reads above the end stays where they are', async ({ page }) => {
    let arrive = () => {}
    const held = new Promise<void>((done) => (arrive = done))
    await page.route(/\/assets\/long-[^/]*\.js$/, async (route) => {
      await held
      await route.continue()
    })
    await open(page, { id: 'c1', title: 'Carrinho vazio', agentIds: ['nina'], messages: many(100), hasOlder: false, activities: [] })
    // The person goes up and reads while it is on its way, as on a slow network.
    await scroller(page).evaluate((list) => (list.scrollTop = list.scrollHeight / 2))
    await painted(page)
    const read = await firstRead(page)
    // Where its words are: the room a long conversation gives each message is around them.
    const words = () =>
      page.evaluate((id) => {
        const row = document.getElementById(id)!
        return row.getBoundingClientRect().top + parseFloat(getComputedStyle(row).paddingTop) - document.querySelector('[data-scroller]')!.getBoundingClientRect().top
      }, read.id)
    const before = await words()
    await expect(scroller(page)).not.toHaveAttribute('data-long', '')

    arrive()
    await expect(scroller(page)).toHaveAttribute('data-long', '')
    await painted(page)
    await painted(page)
    await expect.poll(async () => Math.abs((await words()) - before)).toBeLessThanOrEqual(2)
  })
})
