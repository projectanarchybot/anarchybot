import { readdir, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { expect, type Page } from '@playwright/test'
import { keepThirty, limitForDay, openLimit, saveForDay, tightCard } from '../tight'
import { begin, createAgent, enter, test, type RealServer } from './server'

/** What the fake tool of an account answers when asked about its limits. */
const ROOM = JSON.stringify({
  subscription_type: 'pro',
  rate_limits: { five_hour: { utilization: 10, resets_at: '2100-01-01T00:00:00Z' } },
})

/** Adds a second account of Claude, signed in and with room. */
async function addAccount(page: Page, server: RealServer) {
  await page.evaluate(() => (location.hash = '#/configuracoes'))
  await page.getByRole('region', { name: 'Contas' }).getByRole('button', { name: 'Adicionar conta' }).click()
  const adding = page.getByRole('dialog', { name: 'Adicionar conta' })
  await adding.getByRole('textbox', { name: 'Nome' }).fill('Trabalho')
  await adding.getByRole('button', { name: 'Salvar' }).click()
  // Shown again, with the command that signs it in: its folder is there by now.
  const added = page.getByRole('dialog', { name: 'Conta', exact: true })
  await expect(added.getByRole('button', { name: 'Verificar' })).toBeVisible()
  const accounts = join(server.home, 'data/accounts')
  // The first account of each tool is under its own name, and the added one under an id.
  const id = (await readdir(accounts)).find((one) => one !== 'claude' && one !== 'codex') ?? ''
  await writeFile(join(accounts, id, 'limits.json'), ROOM)
  await writeFile(join(accounts, id, 'signed-in'), '')
  await added.getByRole('button', { name: 'Verificar' }).click()
  await expect(added.getByText('Login feito')).toBeVisible()
  await added.getByRole('button', { name: 'Fechar' }).click()
}

test('an account at its limit is seen, another is chosen, and what is kept is changed', async ({ page, server }) => {
  await enter(page, server)
  await createAgent(page, 'Nina')
  await addAccount(page, server)
  // The fake tool does its part and then reaches a limit that comes back in an hour.
  await begin(page, 'quota 3600 true')
  await expect(page.locator('article').last()).toContainText('did')

  await page.evaluate(() => (location.hash = '#/uso'))
  await page.getByRole('button', { name: 'Limites das contas' }).click()
  const first = page.getByRole('region', { name: 'Claude, Principal' })
  await expect(first).toContainText('Volta')
  await expect(first).toContainText('0% restante')
  // It waits its turn in a line, which opens all there is of it.
  await page.getByRole('dialog', { name: 'Limites das contas' }).getByRole('button', { name: /\d\s*Claude, Trabalho/ }).click()
  const second = page.getByRole('region', { name: 'Claude, Trabalho' })
  await expect(second).toContainText('90% restante')
  await second.getByRole('button', { name: 'Usar esta: Claude, Trabalho' }).click()
  await expect(second).toContainText('Em uso')
  await page.getByRole('dialog', { name: 'Limites das contas' }).getByRole('button', { name: 'Fechar' }).click()

  await page.evaluate(() => (location.hash = '#/configuracoes'))
  await keepThirty(page)
  await openLimit(page)
  await saveForDay(page, '5')

  await page.reload()
  await expect(tightCard(page)).toContainText('30% de cada limite')
  await openLimit(page)
  await expect(limitForDay(page)).toHaveValue('5')
})
