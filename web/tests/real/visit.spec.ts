import { execFile } from 'node:child_process'
import { join } from 'node:path'
import { promisify } from 'node:util'
import { expect } from '@playwright/test'
import { enter, go, press, PROGRAMS, test } from './server'

test('everybody sees that somebody is helping, and ends it at once', async ({ page, server, browser }) => {
  await enter(page, server)
  await go(page, '#/configuracoes/servidor')
  await page.getByRole('button', { name: 'Mudar nome do servidor' }).click()
  await page.getByRole('textbox', { name: 'Nome do servidor' }).fill('Casa')
  await press(page, 'Salvar')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await go(page, '#/conversas')
  const origin = new URL(server.link).origin
  const { stdout } = await promisify(execFile)(join(PROGRAMS, 'anarchy-bot'), ['link', '--visit', '30', '--data', join(server.home, 'data'), '--address', origin])

  const notice = page.getByRole('status').filter({ hasText: 'Alguém está ajudando em “Casa”' })
  await expect(notice).toHaveCount(0)
  const helper = await (await browser.newContext({ locale: 'pt-BR' })).newPage()
  await helper.goto(stdout.trim())
  // Who is only visiting is not told the name of the server.
  await expect(helper.getByText('Alguém está ajudando no servidor')).toBeVisible()
  await expect(helper.locator('body')).not.toContainText('Casa')

  await expect(notice).toContainText(/até \d{1,2}:\d{2}/)
  for (const colorScheme of ['light', 'dark'] as const) {
    await page.emulateMedia({ colorScheme })
    await page.screenshot({ path: `shots/visita-${colorScheme}.png` })
  }

  // On a phone the title takes two lines, and the button stays in reach.
  await page.setViewportSize({ width: 390, height: 844 })
  await expect(page.getByRole('button', { name: 'Encerrar', exact: true })).toBeInViewport({ ratio: 1 })
  await page.screenshot({ path: 'shots/visita-celular.png' })

  await press(page, 'Encerrar')
  await expect(notice).toHaveCount(0)
  await expect.poll(async () => (await helper.request.get(`${origin}/session`)).status()).toBe(401)
  await helper.context().close()
})
