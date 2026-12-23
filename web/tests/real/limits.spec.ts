import { readdir, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { expect, type Page } from '@playwright/test'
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
  await expect(added.getByRole('status')).toHaveText('Login feito')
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
  const second = page.getByRole('region', { name: 'Claude, Trabalho' })
  await expect(second).toContainText('90% restante')
  await second.getByRole('button', { name: 'Usar esta: Claude, Trabalho' }).click()
  await expect(second).toContainText('Em uso')
  await page.getByRole('dialog', { name: 'Limites das contas' }).getByRole('button', { name: 'Fechar' }).click()

  await page.evaluate(() => (location.hash = '#/configuracoes'))
  const card = page.getByRole('region', { name: 'Quando uma conta aperta' })
  await card.getByRole('button', { name: 'Mudar a parte guardada' }).click()
  const keeping = page.getByRole('dialog', { name: 'Guardar para você' })
  await keeping.getByRole('radio', { name: '30%' }).check()
  await keeping.getByRole('button', { name: 'Salvar' }).click()
  await expect(card).toContainText('30% de cada limite')

  const limit = page.getByRole('region', { name: 'Limite de todos' })
  const forDay = page.getByRole('spinbutton', { name: 'Limite por dia, em US$' })
  await limit.getByRole('button', { name: 'Mudar limite' }).click()
  await forDay.fill('5')
  await forDay.press('Enter')
  await expect(forDay).toHaveCount(0)

  await page.reload()
  await expect(card).toContainText('30% de cada limite')
  await limit.getByRole('button', { name: 'Mudar limite' }).click()
  await expect(forDay).toHaveValue('5')
})
