import { expect, type Page } from '@playwright/test'
import { begin, bringIn, composer, enterBesideMain, go, invitation, joined, press, say, settled, test } from './server'

/** What the fake tool tells one person alone. */
const TOLD = 'oitenta reais'

/** As the computer and as the phone show it, light and dark. `shown` gets each shape ready. */
async function photos(page: Page, name: string, shown?: () => Promise<void>): Promise<void> {
  for (const [at, size] of [['', { width: 1440, height: 900 }], ['-celular', { width: 390, height: 844 }]] as const) {
    await page.setViewportSize(size)
    await shown?.()
    for (const colorScheme of ['light', 'dark'] as const) {
      await page.emulateMedia({ colorScheme })
      await page.screenshot({ path: `shots/132-${name}${at}-${colorScheme}.png` })
    }
  }
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.emulateMedia({ colorScheme: 'light' })
}

async function groupDialog(page: Page) {
  await press(page, 'Mais opções')
  await press(page, 'Tom do grupo')
  return page.getByRole('dialog', { name: 'No tom deste grupo' })
}

test('a group keeps to its ways, and tells one person what is theirs alone', async ({ page, server, browser }) => {
  await enterBesideMain(page, server)
  await begin(page, 'Bom dia')
  await settled(page, 2)
  await say(page, '@Lia e @Nina, digam algo')
  await settled(page, 5)
  const group = page.url()

  const ways = await groupDialog(page)
  await ways.getByRole('textbox', { name: 'Instruções para os bots' }).fill('Respostas curtas.')
  await photos(page, 'jeito-do-grupo')
  await ways.getByRole('button', { name: 'Salvar' }).click()
  await expect(ways).toHaveCount(0)

  await press(page, 'Nina neste grupo')
  await press(page, 'Pausar neste grupo')
  await expect(page.getByText('Pausado neste grupo')).toBeVisible()

  const { bia, context } = await bringIn(page, browser)
  await go(page, new URL(group).hash)
  await bia.goto(group)
  await say(bia, 'whisper')
  const only = bia.getByRole('region', { name: 'Só você vê' })
  await expect(only).toContainText(TOLD)
  // The list beside has the word too, as the latest said.
  await expect(page.locator('article').getByText('whisper', { exact: true })).toBeVisible()
  await expect(page.locator('body')).not.toContainText(TOLD)
  await photos(bia, 'so-voce')

  await only.getByRole('button', { name: 'Mostrar a todos' }).click()
  await expect(only).toHaveCount(0)
  await expect(page.locator('article').filter({ hasText: TOLD })).toBeVisible()

  const mine = page.getByRole('article').filter({ hasText: '@Lia e @Nina' }).first()
  await mine.getByRole('button', { name: 'Opções do que você disse' }).click()
  await press(page, 'Quem leu')
  await expect(mine.getByRole('status').filter({ hasText: 'Bia leu' })).toBeVisible()
  await photos(page, 'quem-leu')

  const kept = await groupDialog(page)
  await kept.getByRole('combobox', { name: 'Quem pode escrever' }).selectOption('chosen')
  await kept.getByRole('button', { name: 'Salvar' }).click()
  await expect(bia.getByText('Só algumas pessoas escrevem neste grupo.')).toBeVisible()
  await expect(composer(bia)).toHaveCount(0)
  await context.close()
})

test('who is out asks another to answer, who accepts first', async ({ page, server, browser }) => {
  await enterBesideMain(page, server)
  await go(page, '#/configuracoes/pessoas')
  const invited = await invitation(page, 'bia@exemplo.com')
  // Defect: who came in with the card already on screen was not there to be chosen.
  await go(page, '#/configuracoes/perfil')
  const card = page.getByRole('region', { name: 'Ausência' })
  await expect(card.getByRole('button', { name: 'Configurar' })).not.toHaveAttribute('aria-disabled', 'true')
  const { context, page: bia } = await joined(browser, invited, 'Bia')

  const leaving = page.getByRole('dialog', { name: 'Ausência' })
  const choose = async () => {
    await card.getByRole('button', { name: 'Configurar' }).click()
    await leaving.getByRole('combobox', { name: 'Quem responde os pedidos' }).selectOption({ label: 'Bia' })
  }
  // A window of the settings goes when the page changes shape: it is opened again in each.
  await photos(page, 'estou-fora', choose)
  await choose()
  await leaving.getByRole('button', { name: 'Começar' }).click()
  await expect(card).toContainText('Bia ainda não aceitou responder por você.')

  await go(bia, '#/')
  const asked = bia.getByRole('article', { name: /pede que você responda/ })
  await expect(asked).toBeVisible()
  await photos(bia, 'pedido-para-responder')
  await asked.getByRole('button', { name: 'Aceitar' }).click()
  await expect(bia.getByRole('article', { name: /^Você responde por/ })).toBeVisible()
  await expect(card).toContainText('Bia responde os pedidos.')
  await photos(page, 'cartao-fora', () => expect(card).toContainText('Bia responde os pedidos.'))

  await card.getByRole('button', { name: 'Voltei' }).click()
  await expect(card.getByRole('button', { name: 'Configurar' })).toBeVisible()
  await expect(bia.getByRole('article', { name: /^Você responde por/ })).toHaveCount(0)
  await context.close()
})
