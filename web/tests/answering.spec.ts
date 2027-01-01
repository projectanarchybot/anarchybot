import { expect, test, type Page } from '@playwright/test'
import { emptySettings } from '../src/lib/demo/settings'
import { openConversation, type Server } from './imitated'
import { openLive } from './liveScene'
import { say } from './steer'

const answer = (page: Page) => page.locator('article').last()
const visor = (page: Page) => answer(page).locator('.visor')
const sentence = (page: Page, text: string) => answer(page).locator('[aria-hidden] > span').getByText(text, { exact: true })
const face = (page: Page) => answer(page).locator('.bot')

const step = (server: Server, target: string, status: 'running' | 'done', id = target) =>
  server.tell({ type: 'step', conversationId: 'c1', messageId: 'r1', step: { id, kind: 'read', target, status } })
const text = (server: Server, words: string) => server.tell({ type: 'text', conversationId: 'c1', messageId: 'r1', text: words })

/** The person asked Nina, and the server began the answer. */
async function answering(page: Page): Promise<Server> {
  const server = await openConversation(page)
  await say(page, '@Nina veja o carrinho')
  const { message } = await server.reply('send')
  server.tell({ type: 'message', conversationId: 'c1', message: { ...message, at: Date.now() } })
  server.tell({ type: 'message', conversationId: 'c1', message: { id: 'r1', agentId: 'nina', at: Date.now(), text: '', open: true } })
  server.activities({ agentId: 'nina', state: 'working', since: Date.now() })
  await expect(page.getByText('Nina processando', { exact: true })).toBeVisible()
  return server
}

test('the answer is there thinking as soon as the message is sent, before the server says anything', async ({ page }) => {
  await openConversation(page)
  await say(page, '@Nina veja o carrinho')
  await expect(page.locator('article')).toHaveCount(3)
  await expect(visor(page)).toBeVisible()
  await expect(face(page)).toHaveClass(/thinking/)
  await expect(page.locator('.caret')).toHaveCount(0)
  await expect(page.getByRole('status').filter({ hasText: 'Nina está respondendo' })).toBeAttached()
})

test('a message the server refuses takes the thinking answer away', async ({ page }) => {
  const server = await openConversation(page)
  await say(page, '@Nina veja o carrinho')
  await expect(visor(page)).toBeVisible()
  await server.reply('send', { error: 'invalid' })
  await expect(page.locator('article')).toHaveCount(1)
  await expect(page.locator('.visor')).toHaveCount(0)
  await expect(page.getByRole('alert')).toContainText('Não foi enviado.')
  await expect(page.getByText('@Nina veja o carrinho')).toBeVisible()
})

test('in a group with nobody called, no visor shows before the server chooses', async ({ page }) => {
  const server = await openConversation(page)
  server.tell({ type: 'team', conversationId: 'c1', agentIds: ['nina', 'ivo'] })
  await say(page, 'veja o carrinho')
  await expect(page.getByText('veja o carrinho')).toBeVisible()
  await expect(page.locator('.visor')).toHaveCount(0)
})

test('a turn that has to wait its turn shows no visor', async ({ page }) => {
  const server = await openConversation(page)
  await say(page, '@Nina veja o carrinho')
  await server.reply('send')
  await expect(visor(page)).toBeVisible()
  server.activities({ agentId: 'nina', state: 'queued', position: 2 })
  await expect(page.getByText('Nina na fila', { exact: true })).toBeVisible()
  await expect(page.locator('.visor')).toHaveCount(0)
})

test('two bots of a group answer one at a time, and only the one at work moves', async ({ page }) => {
  const server = await openConversation(page)
  await say(page, '@Nina e @Ivo, vejam')
  await server.reply('send')
  server.tell({ type: 'team', conversationId: 'c1', agentIds: ['nina', 'ivo'] })
  await expect(page.locator('.visor')).toHaveCount(0)
  server.tell({ type: 'message', conversationId: 'c1', message: { id: 'r1', agentId: 'nina', at: Date.now(), text: '', open: true } })
  server.activities({ agentId: 'nina', state: 'working', since: Date.now() }, { agentId: 'ivo', state: 'queued', position: 2, afterAgentId: 'nina' })
  await expect(page.locator('.visor')).toHaveCount(1)
  text(server, 'Pronto.')
  server.tell({ type: 'closed', conversationId: 'c1', messageId: 'r1' })
  server.tell({ type: 'message', conversationId: 'c1', message: { id: 'r2', agentId: 'ivo', at: Date.now(), text: '', open: true } })
  server.activities({ agentId: 'ivo', state: 'working', since: Date.now() })
  await expect(visor(page)).toBeVisible()
  await expect(page.locator('article .bot.thinking')).toHaveCount(1)
})

test('a step is said beside the small visor, changes with the next, and a short one is not said', async ({ page }) => {
  const server = await answering(page)
  step(server, 'a.rs', 'running')
  server.activities({ agentId: 'nina', state: 'working', since: Date.now(), step: { kind: 'read', target: 'a.rs' } })
  await expect(page.getByText('Nina está lendo a.rs')).toBeVisible()
  await expect(sentence(page, 'Lendo a.rs')).toBeVisible()
  await expect(face(page)).toHaveClass(/working/)

  // Ends and another begins and ends at once: the sentence stays, and the short one never shows.
  // Every sentence is written down as it shows, whatever the pace of the machine.
  const shown = await answer(page).evaluateHandle((article) => {
    const said: string[] = []
    const look = () => {
      const now = [...article.querySelectorAll('[aria-hidden] > span')].map((one) => one.textContent).find((one) => one?.startsWith('Lendo')) ?? ''
      if (said.at(-1) !== now) said.push(now)
    }
    look()
    new MutationObserver(look).observe(article, { subtree: true, childList: true, characterData: true })
    return said
  })
  step(server, 'a.rs', 'done')
  step(server, 'curto.rs', 'running')
  step(server, 'curto.rs', 'done')
  step(server, 'b.rs', 'running')
  await expect(sentence(page, 'Lendo b.rs')).toBeVisible()
  expect(await shown.jsonValue()).toEqual(['Lendo a.rs', 'Lendo b.rs'])
  step(server, 'b.rs', 'done')
  server.activities({ agentId: 'nina', state: 'working', since: Date.now() })
  await expect(sentence(page, 'Lendo b.rs')).toHaveCount(0)
  await expect(page.getByText('Nina processando', { exact: true })).toBeVisible()
})

test('words come with the mark of the bot, and a step after them shows under the text', async ({ page }) => {
  const server = await answering(page)
  text(server, 'Olhei o carrinho e ')
  await expect(page.getByText('Nina escrevendo', { exact: true })).toBeVisible()
  await expect(page.locator('.caret')).toHaveCount(1)
  await expect(page.locator('.visor')).toHaveCount(0)

  step(server, 'a.rs', 'running')
  await expect(sentence(page, 'Lendo a.rs')).toBeVisible()
  await expect(page.locator('.caret')).toHaveCount(0)
  await expect(answer(page)).toContainText('Olhei o carrinho e')

  step(server, 'a.rs', 'done')
  text(server, 'achei o defeito.')
  await expect(answer(page)).toContainText('Olhei o carrinho e achei o defeito.')
  await expect(page.locator('.visor')).toHaveCount(0)
})

test('the face smiles at the end and then rests', async ({ page }) => {
  const server = await answering(page)
  text(server, 'Pronto.')
  server.tell({ type: 'closed', conversationId: 'c1', messageId: 'r1' })
  server.activities({ agentId: 'nina', state: 'done', tookMs: 8000 })
  await expect(face(page)).toHaveClass(/done/)
  await expect(page.locator('.caret')).toHaveCount(0)
  await expect(face(page)).not.toHaveClass(/done|working|thinking/, { timeout: 6000 })
})

test('notices are offered under the first task that ended, and not again once answered', async ({ page }) => {
  await page.addInitScript(() => Object.defineProperty(Notification, 'permission', { get: () => 'default' }))
  const server = await answering(page)
  step(server, 'a.rs', 'done')
  text(server, 'Pronto.')
  server.tell({ type: 'closed', conversationId: 'c1', messageId: 'r1' })
  server.activities({ agentId: 'nina', state: 'done', tookMs: 8000 })
  await server.reply('settings', { settings: emptySettings })
  const offer = page.getByRole('region', { name: 'Avisar neste navegador' })
  await expect(offer).toContainText('Deseja ser avisado quando uma tarefa terminar?')
  // It stays after the face stops saying it is done.
  await expect(face(page)).not.toHaveClass(/done/, { timeout: 6000 })
  await expect(offer).toBeVisible()

  await offer.getByRole('button', { name: 'Agora não' }).click()
  await expect(offer).toHaveCount(0)
  expect(await page.evaluate(() => localStorage.getItem('noticeOffer'))).toBe('answered')
})

test('stopped in the middle, what was written stays and nothing moves', async ({ page }) => {
  const server = await answering(page)
  text(server, 'Comecei a ver')
  await page.getByRole('button', { name: 'Parar Nina' }).click()
  await server.next('stop')
  server.tell({ type: 'closed', conversationId: 'c1', messageId: 'r1' })
  server.activities({ agentId: 'nina', state: 'stopped' })
  await expect(answer(page)).toContainText('Comecei a ver')
  await expect(page.locator('.visor, .caret, article .bot.thinking, article .bot.working')).toHaveCount(0)
})

test('coming back in the middle of an answer shows what it is at', async ({ page }) => {
  const server = await openConversation(page)
  server.tell({
    type: 'conversation',
    conversation: {
      id: 'c1',
      title: 'Carrinho vazio',
      agentIds: ['nina'],
      messages: [{ id: 'r1', agentId: 'nina', at: Date.now(), text: '', open: true, steps: [{ id: 's', kind: 'read', target: 'a.rs', status: 'running' }] }],
      hasOlder: false,
      activities: [{ agentId: 'nina', state: 'working', since: Date.now(), step: { kind: 'read', target: 'a.rs' } }],
    },
  })
  await expect(sentence(page, 'Lendo a.rs')).toBeVisible()
})

test('with less motion, the dots stay still and the words come without fading', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' })
  const server = await answering(page)
  const dot = visor(page).locator('i').first()
  await expect(dot).toHaveCSS('animation-name', 'none')
  text(server, 'Palavras que chegam.')
  await expect(page.locator('.fresh').first()).toHaveCSS('animation-name', 'none')
})

test('the list shows three dots in place of the hour of who is answering', async ({ page }) => {
  await openLive(page)
  const row = page.getByRole('link', { name: /^Ivo/ }).first()
  await expect(row.locator('.dots')).toBeVisible()
  await expect(row.getByText('Agora')).toHaveCount(0)
})
