import { readdir } from 'node:fs/promises'
import { join } from 'node:path'
import { expect, type Page } from '@playwright/test'
import { problemsOf } from '../problems'
import { card, backupOptions } from '../regions'
import { begin, createAgent, enter, go, test } from './server'

const dialog = (page: Page, name: string | RegExp) => page.getByRole('dialog', { name })

/** The checks start programs of the system, slow on a busy one. */
const CHECKED = { timeout: 20_000 }

test('the disk, the checks and the tools are told by the real server', async ({ page, server }) => {
  const problems = problemsOf(page)
  await enter(page, server)
  await go(page, '#/configuracoes/espaco')
  await expect(card(page, 'Espaço')).toContainText('Só é removido o que pode ser recriado.')
  await go(page, '#/configuracoes/provedores')
  await expect(card(page, 'Ferramentas em dia')).toContainText('Claude Code 9.9')
  await go(page, '#/configuracoes/certo')
  await expect(card(page, 'Tudo certo?')).toContainText('em ordem', CHECKED)
  await card(page, 'Tudo certo?').getByRole('button', { name: 'Verificar' }).click()
  await expect(card(page, 'Tudo certo?')).toContainText('em ordem', CHECKED)
  expect(problems).toEqual([])
})

test('the real server is put right from its card, in a time that is told', async ({ page, server }) => {
  const problems = problemsOf(page)
  await enter(page, server)
  await go(page, '#/configuracoes/tudo')
  // Its name is the one of the computer, so the card is found by what only it has.
  const casa = page.getByRole('region').filter({ has: page.getByRole('button', { name: 'O que aconteceu' }) })
  const started = Date.now()
  await casa.getByRole('button', { name: 'Consertar' }).click()
  await expect(dialog(page, 'Consertar').getByRole('button', { name: 'Tentar novamente' })).toBeVisible(CHECKED)
  console.log(`The whole repair took ${Date.now() - started} ms on ${process.platform}`)
  expect(problems).toEqual([])
})

test('another program asks a bot with its key, and loses the access', async ({ page, server }) => {
  await enter(page, server)
  await createAgent(page, 'Nina')
  await go(page, '#/configuracoes/outrosApps')
  const apps = card(page, 'Outros apps')
  await apps.getByRole('button', { name: 'Dar acesso a um app' }).click()
  const giving = dialog(page, 'Dar acesso a um app')
  await giving.getByRole('textbox', { name: 'Nome' }).fill('Editor')
  await giving.getByRole('switch', { name: /^Nina/ }).check()
  await giving.getByRole('button', { name: 'Criar chave' }).click()
  const made = dialog(page, 'Editor')
  const key = (await made.locator('code').first().innerText()).trim()
  await made.getByRole('button', { name: 'Fechar' }).click()

  const ask = () =>
    page.request.post(`${new URL(server.link).origin}/mcp`, {
      headers: { authorization: `Bearer ${key}` },
      data: { jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name: 'ask', arguments: { bot: 'Nina', message: 'echo Pronto' } } },
    })
  const answered = (await (await ask()).json()) as { result: { content: { text: string }[] } }
  expect(answered.result.content[0]?.text).toBe('Pronto')

  await apps.getByRole('button', { name: /^Editor/ }).click()
  const asked = dialog(page, 'Editor')
  await expect(asked).toContainText('echo Pronto')
  await expect(asked).toContainText('Nina,')
  await asked.getByRole('button', { name: 'Remover o acesso' }).click()
  await dialog(page, 'Remover o acesso de Editor?').getByRole('button', { name: 'Remover o acesso' }).click()
  await expect(apps).toContainText('Desativado até você criar uma chave.')
  expect((await ask()).status()).toBe(401)
})

test('the real server goes back to before a conversation was deleted, and starts again', async ({ page, server }) => {
  test.skip(process.platform === 'win32', 'the program that starts again there is another process, which the test does not hold')
  await enter(page, server)
  // The changes are kept from the first copy on, which it makes by itself.
  const copies = async () => (await readdir(join(server.home, 'data/moments')).catch(() => [])).filter((name) => name.endsWith('.db'))
  await expect.poll(copies).not.toHaveLength(0)
  await createAgent(page, 'Nina')
  await begin(page, 'echo Viagem')
  await expect(page.locator('article').last()).toContainText('Viagem')
  await page.getByRole('button', { name: 'Mais opções' }).click()
  await page.getByRole('button', { name: 'Apagar conversa' }).click()
  await dialog(page, /^Apagar/).getByRole('button', { name: 'Apagar', exact: true }).click()
  await begin(page, 'echo Depois')
  await expect(page.locator('article').last()).toContainText('Depois')

  await go(page, '#/configuracoes/servidor')
  await (await backupOptions(page)).getByRole('button', { name: 'Restaurar no tempo' }).click()
  const back = dialog(page, 'Restaurar até quando?')
  await back.getByRole('button', { name: 'Usar' }).click()
  const before = server.link
  await back.getByRole('button', { name: 'Restaurar', exact: true }).click()
  await expect.poll(() => server.link, { timeout: 30_000 }).not.toBe(before)

  await page.goto(server.link)
  await go(page, '#/conversas')
  await expect(page.getByRole('link', { name: /echo Viagem/ }).first()).toBeVisible()
  await expect(page.getByRole('link', { name: /echo Depois/ })).toHaveCount(0)
})
