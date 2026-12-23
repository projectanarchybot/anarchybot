import { readFile } from 'node:fs/promises'
import { join } from 'node:path'
import { expect } from '@playwright/test'
import { problemsOf } from '../problems'
import { RealServer, test } from './server'

test('the private network is turned on with the code, brings another device in and goes off', async ({ page }) => {
  const server = await RealServer.start(undefined, { tailscale: true })
  try {
    const problems = problemsOf(page)
    await page.goto(server.link)
    await page.evaluate(() => (location.hash = '#/configuracoes/lugar'))
    const card = page.getByRole('region', { name: 'Usar de qualquer lugar' })
    await card.getByRole('button', { name: 'Ligar', exact: true }).click()
    const asked = page.getByRole('dialog', { name: 'Ligar nos seus aparelhos?' })
    await asked.getByRole('textbox', { name: 'Código da janela do programa' }).fill(server.code)
    await asked.getByRole('button', { name: 'Ligar' }).click()
    await expect(card).toContainText('casa.exemplo.ts.net')

    await card.getByRole('button', { name: 'Entrar em outro aparelho' }).click()
    await expect(page.getByRole('img', { name: 'Desenho para a câmera do outro aparelho' })).toBeVisible()
    await page.getByRole('dialog').getByRole('button', { name: 'Fechar' }).click()

    await card.getByRole('button', { name: 'Desligar' }).click()
    await expect(card).toContainText('Em casa e na rua, só para você')
    const asks = await readFile(join(server.home, 'tailscale.log'), 'utf8')
    expect(asks).toContain('serve --bg --https=443 http://127.0.0.1:')
    expect(asks).toContain('serve --https=443 --set-path=/ off')
    expect(problems).toEqual([])
  } finally {
    await server.remove()
  }
})
