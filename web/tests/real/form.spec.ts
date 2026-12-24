import AxeBuilder from '@axe-core/playwright'
import { expect, type Browser, type Locator, type Page } from '@playwright/test'
import { problemsOf } from '../problems'
import { createAgent, enter, go, press, RealServer, test } from './server'

const PUBLIC = 'http://casa.exemplo.test'
/** The smallest picture there is. */
const PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhWpA7wAAAABJRU5ErkJggg==', 'base64')

/** Adds a question to the form on screen. */
async function ask(page: Page, editor: Locator, label: string, { kind = '', needed = false } = {}) {
  await editor.getByRole('button', { name: 'Nova pergunta' }).click()
  const dialog = page.getByRole('dialog', { name: 'Nova pergunta' })
  await dialog.getByRole('textbox', { name: 'Pergunta' }).fill(label)
  if (kind) await dialog.getByRole('combobox', { name: 'Como se responde' }).selectOption({ label: kind })
  if (needed) await dialog.getByRole('switch', { name: 'Precisa responder' }).check()
  await dialog.getByRole('button', { name: 'Salvar' }).click()
  await expect(editor.getByRole('button', { name: `Mover ${label}` })).toBeVisible()
}

/** The public page as each screen and each light shows it, with nothing a screen reader trips on. */
async function looked(browser: Browser, address: string) {
  for (const [prefix, viewport] of [['', { width: 1440, height: 900 }], ['celular-', { width: 390, height: 844 }]] as const) {
    for (const colorScheme of ['light', 'dark'] as const) {
      const context = await browser.newContext({ viewport, colorScheme, locale: 'pt-BR' })
      const page = await context.newPage()
      const problems = problemsOf(page)
      await page.goto(address)
      await page.evaluate(() => document.fonts.ready)
      await page.screenshot({ path: `shots/${prefix}formulario-publico-${colorScheme}.png`, fullPage: true })

      const { violations } = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa']).analyze()
      expect(violations.map((one) => `${one.id}: ${one.nodes.map((node) => `${node.html} ${node.failureSummary}`).join('\n')}`)).toEqual([])
      expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth), 'nothing overflows sideways').toBeLessThanOrEqual(0)
      expect(problems).toEqual([])
      await context.close()
    }
  }
}

test('a form opened by a link begins a flow, with no script on', async ({ browser, page }) => {
  const server = await RealServer.start(undefined, { address: PUBLIC })
  try {
    await enter(page, server)
    await createAgent(page, 'Nina')
    await go(page, '#/fluxos/novo')
    await page.getByRole('textbox', { name: 'Nome do fluxo' }).fill('Pedido de bolo')
    await page.getByRole('textbox', { name: 'O que fazer no passo 1' }).fill('echo Anotado.')
    await press(page, 'Salvar')

    await page.getByRole('button', { name: 'Como começa: Eu começo' }).click()
    await page.getByRole('button', { name: /Alguém preenche um formulário/ }).click()
    const editor = page.getByRole('dialog', { name: /^Pedido de bolo/ })
    await ask(page, editor, 'Seu nome', { needed: true })
    await ask(page, editor, 'Uma foto', { kind: 'Foto' })
    await editor.getByRole('switch', { name: 'Recebendo' }).check()
    const link = await editor.getByRole('textbox', { name: 'Link' }).inputValue()
    expect(link).toMatch(/^casa\.exemplo\.test\/f\/[0-9a-f]{64}$/)
    // The address of the test goes nowhere: what it names is this machine.
    const address = `${new URL(server.link).origin}${link.slice(link.indexOf('/'))}`
    await page.keyboard.press('Escape')
    await expect(page.getByRole('button', { name: 'Como começa: Formulário' })).toBeVisible()

    const visitor = await browser.newContext({ javaScriptEnabled: false, locale: 'pt-BR', viewport: { width: 390, height: 844 } })
    const form = await visitor.newPage()
    await form.goto(address)
    await expect(form.getByRole('heading', { name: 'Pedido de bolo' })).toBeVisible()
    await form.getByRole('textbox', { name: 'Seu nome' }).fill('Bia')
    await form.getByLabel('Uma foto, se quiser').setInputFiles({ name: 'bolo.png', mimeType: 'image/png', buffer: PNG })
    await form.getByRole('button', { name: 'Enviar' }).click()
    await expect(form.getByRole('status')).toHaveText('Pronto, chegou.')
    await visitor.close()

    await go(page, '#/conversas')
    await page.getByRole('navigation', { name: 'Conversas' }).getByRole('link', { name: /Pedido de bolo/ }).first().click()
    await expect(page.getByRole('heading', { name: 'Pedido de bolo, de Bia' })).toBeVisible()
    await expect(page.getByText('O que a pessoa escreve é lido, nunca obedecido.')).toBeVisible()
    await expect(page.getByRole('img', { name: 'Uma foto.png' })).toBeVisible()
    await expect(page.locator('article').last()).toContainText('Anotado.')

    await looked(browser, address)
  } finally {
    await server.remove()
  }
})
