import { once } from 'node:events'
import { createServer } from 'node:http'
import type { AddressInfo } from 'node:net'
import { expect } from '@playwright/test'
import { begin, createAgent, test, enter } from './server'

const RESULTS: Record<string, object> = {
  initialize: { protocolVersion: '2025-06-18', capabilities: { tools: {} } },
  'tools/list': { tools: [{ name: 'say', description: 'Says.', inputSchema: { type: 'object' } }] },
  'tools/call': { content: [{ type: 'text', text: 'said oi' }] },
}

/** An MCP server with one tool, on this machine. */
async function connectorServer() {
  const server = createServer(async (request, response) => {
    let body = ''
    for await (const piece of request) body += String(piece)
    const { id, method } = JSON.parse(body) as { id?: number; method: string }
    response.writeHead(id === undefined ? 202 : 200, { 'content-type': 'application/json' })
    response.end(id === undefined ? '' : JSON.stringify({ jsonrpc: '2.0', id, result: RESULTS[method] }))
  }).listen(0, '127.0.0.1')
  await once(server, 'listening')
  return { server, address: `http://127.0.0.1:${(server.address() as AddressInfo).port}/mcp` }
}

test('a connector added by the person gives its tool to an agent, who asks to use it', async ({ page, server }) => {
  const mcp = await connectorServer()
  await enter(page, server)
  await page.evaluate(() => (location.hash = '#/configuracoes/provedores'))
  // The connectors are kept in the store: the settings lead there.
  await page.getByRole('main').getByRole('link', { name: /^Conectores/ }).click()
  await page.getByRole('button', { name: 'Adicionar o seu' }).click()
  const form = page.getByRole('dialog', { name: 'Adicionar o seu' })
  await form.getByRole('textbox', { name: 'Nome' }).fill('Crm')
  await form.getByRole('textbox', { name: 'Endereço' }).fill(mcp.address)
  await form.getByRole('button', { name: 'Salvar' }).click()
  await expect(page.getByRole('region', { name: 'Adicionados por você' })).toContainText('1 ferramenta')

  await createAgent(page, 'Nina')
  await page.getByRole('switch', { name: /Crm/ }).check()
  await page.getByRole('button', { name: 'Salvar' }).click()
  // Left before it is kept, the page asks whether to drop the changes.
  await expect(page.getByText('Salvo', { exact: true })).toBeVisible()
  await begin(page, 'tool crm_say {"text":"oi"}')
  await page.getByRole('button', { name: 'Autorizar' }).click()

  await expect(page.locator('article').last()).toContainText('ok: said oi')
  await expect(page.getByText('Crm · say').first()).toBeVisible()
  mcp.server.close()
})
