import { join } from 'node:path'
import { expect } from '@playwright/test'
import { begin, enter, PROGRAMS, test } from './server'

/** The fake tool, speaking the protocol of other tools. */
const COMMAND = `"${join(PROGRAMS, process.platform === 'win32' ? 'fake-cli.exe' : 'fake-cli')}" acp`

test('a tool of the person is added, given to a bot and asks before it acts', async ({ page, server }) => {
  await enter(page, server)
  await page.evaluate(() => (location.hash = '#/configuracoes/ferramentas'))
  const tools = page.getByRole('region', { name: 'Outras ferramentas' })
  await tools.getByRole('button', { name: 'Pôr outra ferramenta' }).click()
  await page.getByRole('button', { name: /Uma ferramenta sua/ }).click()
  const own = page.getByRole('dialog', { name: 'Uma ferramenta sua' })
  await own.getByRole('textbox', { name: 'Nome' }).fill('Loja')
  await own.getByRole('textbox', { name: 'Comando' }).fill(COMMAND)
  await own.getByRole('button', { name: 'Testar' }).click()
  await expect(own.getByRole('status')).toContainText('pede permissão antes de agir')
  await own.getByRole('button', { name: 'Salvar' }).click()
  await expect(tools).toContainText('Pronta')

  await page.evaluate(() => (location.hash = '#/agentes/novo'))
  await page.getByRole('textbox', { name: 'Nome' }).fill('Nina')
  await page.getByRole('radio', { name: 'Loja' }).check()
  await page.getByRole('button', { name: 'Salvar' }).click()
  await begin(page, 'bash make')
  const card = page.getByRole('region', { name: 'Nina quer rodar um comando' })
  await expect(card.getByRole('code')).toHaveText('make')
  await card.getByRole('button', { name: 'Autorizar' }).click()

  await expect(page.locator('article').last().getByText('yes', { exact: true })).toBeVisible()
})
