import { expect, test } from '@playwright/test'
import { problemsOf } from './problems'

test('the browser of an agent is watched, taken over and given back', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=still#/conversa/pix')
  await page.getByRole('button', { name: 'Mais opções' }).click()
  await page.getByRole('button', { name: 'Navegador', exact: true }).click()
  await expect(page).toHaveURL(/#\/navegador\/pix$/)

  await expect(page.getByRole('textbox', { name: 'Endereço' })).toHaveValue('loja-da-ana.exemplo/pedidos')
  await expect(page.getByRole('listitem').filter({ hasText: 'Lendo o pedido 1043' })).toContainText('1:12')
  await expect(page.getByText('Senha, código por mensagem e pagamento ficam com você.')).toBeVisible()
  const picture = page.getByRole('img', { name: 'Página aberta: Pedidos' })
  // The frame that came was drawn, at the size the server was told.
  await expect.poll(() => picture.evaluate((canvas: HTMLCanvasElement) => canvas.width === Math.round(canvas.clientWidth))).toBe(true)

  await page.getByRole('button', { name: 'Assumir' }).click()
  await expect(page.getByRole('textbox', { name: 'Teclado da página' })).toBeVisible()
  await page.locator('canvas').click()
  await expect(page.getByRole('textbox', { name: 'Teclado da página' })).toBeFocused()
  await page.keyboard.press('Shift+Escape')
  await expect(page.getByRole('textbox', { name: 'Teclado da página' })).not.toBeFocused()
  await page.getByRole('button', { name: 'Devolver' }).click()
  await expect(page.getByRole('textbox', { name: 'Teclado da página' })).toHaveCount(0)

  await page.getByText('Ler a página em texto').click()
  await expect(page.getByText('1043 · Clara')).toBeVisible()
  const address = page.getByRole('textbox', { name: 'Endereço' })
  await address.fill('file:///etc/passwd')
  await address.press('Enter')
  await expect(page.getByRole('alert')).toContainText('Só endereços http e https')

  await page.getByRole('button', { name: 'Voltar à conversa' }).click()
  await expect(page).toHaveURL(/#\/conversa\/pix$/)
  expect(problems).toEqual([])
})
