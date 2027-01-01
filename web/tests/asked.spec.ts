/** What the bots ask: the held button, the no with its reason, several at once and what stands. */
import { expect, test, type Page } from '@playwright/test'
import type { Approval } from '../src/lib/protocol'
import { openConversation, Server, workspace } from './imitated'

const at = () => ({ conversationId: 'c1', projectId: 'loja', title: 'Carrinho vazio', messageId: 'r1', agentId: 'nina', at: Date.now() })
const command = (id: string, more: Partial<Approval> = {}): Approval => ({
  id,
  kind: 'command',
  target: `make ${id}`,
  command: `make ${id}`,
  expiresAt: Date.now() + 600_000,
  ...more,
})

/** The first screen with these waiting. */
async function home(page: Page, ...approvals: Approval[]): Promise<Server> {
  const server = await Server.on(page)
  await page.goto('/')
  await server.welcome({ ...workspace, requests: approvals.map((approval) => ({ ...at(), approval })) })
  await server.reply('home', { home: { callsMe: '', ready: [], coming: [] } })
  return server
}

/** A conversation where Nina asked this. */
async function asked(page: Page, approval: Approval): Promise<Server> {
  const server = await openConversation(page)
  server.tell({ type: 'message', conversationId: 'c1', message: { id: 'r1', agentId: 'nina', at: Date.now(), text: 'Posso?' } })
  server.tell({ type: 'approval', conversationId: 'c1', messageId: 'r1', approval })
  return server
}

test('a serious yes takes the button held: a tap does nothing, and Enter takes two', async ({ page }) => {
  const server = await home(page, command('a1', { weight: 'hold' }))
  const card = page.getByRole('article', { name: 'Executar um comando' })
  const hold = card.getByRole('button', { name: 'Segure para autorizar' })
  await hold.click()
  await expect(hold).toBeVisible()
  await hold.press('Enter')
  await expect(card.getByRole('button', { name: 'Segure para autorizar' })).toHaveText('Aperte novamente para confirmar')
  await hold.press('Enter')
  expect(await server.reply('answer')).toMatchObject({ approvalId: 'a1', answer: 'once' })
})

test('held for a second it is allowed, and let go before it is not', async ({ page }) => {
  const server = await home(page, command('a1', { weight: 'hold' }))
  const hold = page.getByRole('button', { name: 'Segure para autorizar' })
  await hold.click({ delay: 300 })
  await expect(hold).toHaveText('Segure para autorizar')
  await hold.click({ delay: 1300 })
  expect(await server.reply('answer')).toMatchObject({ approvalId: 'a1', answer: 'once' })
})

// What it says while held is shorter: a button that shrank would leave the pointer outside and pay nothing.
test('held by its far edge, the button does not shrink from under the pointer', async ({ page }) => {
  const server = await home(page, command('a1', { kind: 'confirm', target: 'Pagar', command: 'Valor: R$ 320', weight: 'hold' }))
  const hold = page.getByRole('button', { name: 'Segure para pagar' })
  const { width, height } = (await hold.boundingBox())!
  await hold.click({ position: { x: width - 8, y: height / 2 }, delay: 1300 })
  expect(await server.reply('answer')).toMatchObject({ approvalId: 'a1', answer: 'once' })
})

test('a serious request answered outside the program shows its code', async ({ page }) => {
  const server = await home(page, command('a1', { weight: 'hold', coded: true }))
  await page.getByRole('button', { name: 'Mostrar o código' }).click()
  await server.reply('answerCode', { answerCode: { code: { code: '482913', expiresAt: Date.now() + 300_000 } } })
  await expect(page.getByText('482 913')).toBeVisible()
})

test('a no may say why, and the bot gets it', async ({ page }) => {
  const server = await asked(page, command('a1'))
  const card = page.getByRole('region', { name: 'Nina solicita: executar um comando' })
  await card.getByRole('button', { name: 'Informar o motivo da recusa' }).click()
  await expect(card.getByRole('heading', { name: 'O que faltou?' })).toBeFocused()
  await card.getByRole('radio', { name: 'Está errado' }).check()
  await card.getByRole('textbox', { name: 'motivo' }).fill('O nome é Clara')
  await card.getByRole('button', { name: 'Recusar e informar' }).click()
  expect(await server.reply('answer')).toMatchObject({ approvalId: 'a1', answer: 'refuse', why: 'Está errado. O nome é Clara' })
})

test('what was answered stays short, with what it gave and where it came from', async ({ page }) => {
  const done = command('a1', { answer: 'once', worked: true, origin: { from: 'routine', name: 'E-mails da manhã' } })
  await asked(page, done)
  await expect(page.getByText('Da rotina E-mails da manhã')).toBeVisible()
  await expect(page.getByText('Feito', { exact: true })).toBeVisible()
  await expect(page.getByRole('region', { name: 'Nina solicita: executar um comando' })).toHaveCount(0)
})

test('several are answered at once, never the serious one', async ({ page }) => {
  const server = await home(page, command('a1'), command('a2'), command('a3', { weight: 'hold' }))
  const group = page.getByRole('region', { name: '3 solicitações aguardam você' })
  await expect(group.getByRole('checkbox')).toHaveCount(2)
  await expect(group).toContainText('Responda você mesmo')
  await group.getByRole('button', { name: 'Autorizar os 2' }).click()
  expect(await server.reply('answer')).toMatchObject({ approvalId: 'a1', answer: 'once', together: true })
  expect(await server.reply('answer')).toMatchObject({ approvalId: 'a2', answer: 'once', together: true })
})

test('one the server leaves out of a group is told', async ({ page }) => {
  const server = await home(page, command('a1'), command('a2'))
  const group = page.getByRole('region', { name: '2 solicitações aguardam você' })
  await group.getByRole('checkbox').first().uncheck()
  await group.getByRole('button', { name: 'Autorizar o marcado' }).click()
  expect(await server.reply('answer', { error: 'it no longer waits', reason: 'invalid' })).toMatchObject({ approvalId: 'a2' })
  await expect(group.getByRole('alert')).toBeVisible()
})

test('what stands without asking is seen and taken back, one or all', async ({ page }) => {
  await page.goto('/?scene=still#/configuracoes/confianca')
  const standing = page.getByRole('region', { name: 'Sempre permitido' })
  await expect(standing.getByRole('listitem')).toHaveCount(3)
  await expect(standing).toContainText('usou 41 vezes')
  await expect(standing).toContainText('Nunca usou')
  await standing.getByRole('button', { name: 'Retirar: Arquivar promoções' }).click()
  await expect(standing.getByRole('listitem')).toHaveCount(2)
  await standing.getByRole('button', { name: 'Retirar todos' }).click()
  await expect(standing).toContainText('Nada ainda: tudo exige a sua aprovação.')

  const wait = page.getByRole('combobox', { name: 'Se eu não responder' })
  await wait.selectOption({ label: 'A solicitação vence em 7 dias' })
  await expect(wait).toHaveValue(String(7 * 24 * 3_600_000))
  await expect(page.getByRole('switch', { name: /Me avisar também por e-mail/ })).toBeChecked()
})

test('the group, the held button and the answered ones fit a phone', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/?scene=asks')
  await expect(page.getByRole('region', { name: '4 solicitações aguardam você' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Segure para pagar' })).toBeVisible()
  const wide = await page.evaluate(() => [...document.querySelectorAll('main *')].filter((one) => one.getBoundingClientRect().right > window.innerWidth + 1 && !one.closest('.overflow-x-auto')).length)
  expect(wide).toBe(0)
})
