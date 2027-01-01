import { join } from 'node:path'
import { expect } from '@playwright/test'
import { tryOwnTool } from '../ownTool'
import { begin, createAgent, enter, PROGRAMS, test } from './server'

/** The fake tool, speaking the protocol of other tools. */
const COMMAND = `"${join(PROGRAMS, process.platform === 'win32' ? 'fake-cli.exe' : 'fake-cli')}" acp`

test('a tool of the person is added, given to a bot and asks before it acts', async ({ page, server }) => {
  await enter(page, server)
  await page.evaluate(() => (location.hash = '#/configuracoes/ferramentas'))
  const own = await tryOwnTool(page, 'Loja', COMMAND)
  await own.getByRole('button', { name: 'Salvar' }).click()
  await expect(page.getByRole('region', { name: 'Outras ferramentas' })).toContainText('Pronta')

  await createAgent(page, 'Nina', { program: 'Loja' })
  await begin(page, 'bash make')
  const card = page.getByRole('region', { name: 'Nina solicita: executar um comando' })
  await expect(card.getByRole('code')).toHaveText('make')
  await card.getByRole('button', { name: 'Autorizar' }).click()

  await expect(page.locator('article').last().getByText('yes', { exact: true })).toBeVisible()
})
