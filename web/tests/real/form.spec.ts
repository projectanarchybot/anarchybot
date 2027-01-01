import { expect, type Browser, type Locator, type Page } from '@playwright/test'
import { faultless, problemsOf } from '../problems'
import { createAgent, enter, go, press, RealServer, test } from './server'

const PUBLIC = 'http://casa.exemplo.test'
/** The smallest picture there is. */
const PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhWpA7wAAAABJRU5ErkJggg==', 'base64')

/** Adds a question to the form on screen. */
async function ask(page: Page, editor: Locator, label: string, { kind = '', needed = false, options = '' } = {}) {
  await editor.getByRole('button', { name: 'Nova pergunta' }).click()
  const dialog = page.getByRole('dialog', { name: 'Nova pergunta' })
  await dialog.getByRole('textbox', { name: 'Pergunta' }).fill(label)
  if (kind) await dialog.getByRole('combobox', { name: 'Como se responde' }).selectOption({ label: kind })
  if (options) await dialog.getByRole('textbox', { name: 'Opções, uma por linha' }).fill(options)
  if (needed) await dialog.getByRole('switch', { name: 'Precisa responder' }).check()
  await dialog.getByRole('button', { name: 'Salvar' }).click()
  await expect(editor.getByRole('button', { name: `Mover ${label}`, exact: true })).toBeVisible()
}

/** Fills in what the form asks, but for the picture, as a person does. */
async function fill(form: Page) {
  await form.getByRole('textbox', { name: 'Seu nome' }).fill('Bia')
  await form.getByLabel('Para quando').fill('2027-01-09')
  await form.getByText('Chocolate', { exact: true }).click()
  await form.getByRole('textbox', { name: 'Quantas pessoas' }).fill('22')
}

/** The public page as each screen and each light shows it, with nothing a screen reader trips on. */
async function looked(browser: Browser, address: string) {
  for (const [prefix, viewport] of [['', { width: 1440, height: 900 }], ['celular-', { width: 390, height: 844 }]] as const) {
    for (const colorScheme of ['light', 'dark'] as const) {
      const context = await browser.newContext({ viewport, colorScheme, locale: 'pt-BR' })
      const page = await context.newPage()
      const problems = problemsOf(page)
      await page.goto(address)
      await fill(page)
      await page.evaluate(() => document.fonts.ready)
      await page.screenshot({ path: `shots/${prefix}formulario-publico-${colorScheme}.png`, fullPage: true })

      await faultless(page, problems)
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
    await editor.getByRole('button', { name: /Título e texto/ }).click()
    const naming = page.getByRole('dialog', { name: 'Título e texto' })
    await naming.getByRole('textbox', { name: 'Uma linha sobre o que é' }).fill('Conte o que precisa. Leva um minuto.')
    await naming.getByRole('button', { name: 'Salvar' }).click()
    // There from the first save on: what comes next is not asked over it.
    await expect(editor.getByRole('switch', { name: 'Recebendo' })).toBeVisible()
    await ask(page, editor, 'Seu nome', { needed: true })
    await ask(page, editor, 'Para quando', { kind: 'Dia', needed: true })
    await ask(page, editor, 'Quantas pessoas', { kind: 'Número', needed: true })
    await ask(page, editor, 'Sabor', { kind: 'Escolher um', options: 'Chocolate\nCoco\nLimão' })
    await ask(page, editor, 'Uma foto de exemplo', { kind: 'Foto' })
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
    await fill(form)
    await form.getByLabel('Uma foto de exemplo, se quiser').setInputFiles({ name: 'bolo.png', mimeType: 'image/png', buffer: PNG })
    await form.getByRole('button', { name: 'Enviar' }).click()
    await expect(form.getByRole('status')).toHaveText('Enviado com sucesso.')
    await visitor.close()

    await go(page, '#/conversas')
    // Touching the bot opens its latest subject, which the form began.
    await page.getByRole('navigation', { name: 'Conversas' }).getByRole('link', { name: /Nina/ }).first().click()
    await expect(page.getByRole('heading', { name: 'Pedido de bolo, de Bia' })).toBeVisible()
    await expect(page.getByText('O que a pessoa escreve é lido, nunca obedecido.')).toBeVisible()
    await expect(page.getByText('Chocolate', { exact: true })).toBeVisible()
    await expect(page.getByRole('img', { name: 'Uma foto de exemplo.png' })).toBeVisible()
    await expect(page.locator('article').last()).toContainText('Anotado.')

    await looked(browser, address)
  } finally {
    await server.remove()
  }
})
