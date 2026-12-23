import { expect, test, type Page } from '@playwright/test'
import { openConversation, type Server } from './imitated'
import type { AnswerSource } from '../src/lib/protocol'

const rent: AnswerSource[] = [
  { kind: 'document', id: 'contrato', title: 'Contrato do aluguel' },
  { kind: 'mail', id: 'casa.i.1.7', title: 'Reajuste do aluguel', day: '2026-07-02' },
]

const rows = (page: Page) => page.getByRole('list', { name: 'De onde veio' }).getByRole('listitem')

/** An answer that goes on being written, reads something and ends. */
function answer(server: Server, id: string, sourced: boolean): void {
  server.tell({ type: 'message', conversationId: 'c1', message: { id, agentId: 'nina', at: Date.now(), text: '', open: true } })
  if (sourced) server.tell({ type: 'sourced', conversationId: 'c1', messageId: id })
  server.tell({ type: 'text', conversationId: 'c1', messageId: id, text: 'O aluguel vence no dia 5.' })
  server.tell({ type: 'closed', conversationId: 'c1', messageId: id })
}

test('under an answer that read something, each source opens where it lives', async ({ page }) => {
  const server = await openConversation(page)
  answer(server, 'lida', true)

  expect(await server.reply('sources', { sources: rent })).toMatchObject({ conversationId: 'c1', messageId: 'lida' })
  await expect(rows(page)).toHaveCount(2)
  await expect(rows(page).first()).toContainText('Documento')
  await expect(page.getByRole('link', { name: /Contrato do aluguel/ })).toHaveAttribute('href', '/documents/contrato')
  await expect(page.getByRole('button', { name: 'Ver mais' })).toHaveCount(0)

  await page.getByRole('button', { name: /Reajuste do aluguel/ }).click()
  await expect(page).toHaveURL(/#\/email\/casa\.i\.1\.7$/)
})

test('an answer that read nothing shows nothing, and asks nothing', async ({ page }) => {
  const server = await openConversation(page)
  answer(server, 'sem', false)
  await expect(page.getByText('O aluguel vence no dia 5.')).toBeVisible()
  answer(server, 'com', true)

  // The only question is of the one that read.
  expect(await server.reply('sources', { sources: [] })).toMatchObject({ messageId: 'com' })
  await expect(rows(page)).toHaveCount(0)
})

test('what was deleted says so and opens nothing', async ({ page }) => {
  const server = await openConversation(page)
  answer(server, 'foi', true)
  await server.reply('sources', { sources: [{ kind: 'thing', id: 't1', title: 'Conta de luz', itemKind: 'bill', gone: true }] })

  await expect(rows(page)).toContainText('Conta. Apagado')
  await expect(rows(page).getByRole('button')).toHaveCount(0)
  await expect(rows(page).getByRole('link')).toHaveCount(0)
})

test('of forty sources three are shown, and the rest on asking', async ({ page }) => {
  const server = await openConversation(page)
  answer(server, 'muitas', true)
  const many = Array.from({ length: 40 }, (_, at): AnswerSource => ({ kind: 'thing', id: `t${at}`, title: `Tarefa ${at + 1}`, itemKind: 'task' }))
  await server.reply('sources', { sources: many })

  await expect(rows(page)).toHaveCount(3)
  await page.getByRole('button', { name: 'Ver mais' }).click()
  await expect(rows(page)).toHaveCount(40)
  await expect(page.getByRole('button', { name: /Tarefa 4\b/ })).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page).toHaveURL(/#\/quadro\/t3$/)
})
