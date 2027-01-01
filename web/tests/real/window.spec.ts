/**
 * The window of a bot as who visits a site meets it: a page of another origin with the code of the
 * site on it, a browser of its own that finds both by name, and the real server with the fake tool.
 */

import { once } from 'node:events'
import { createServer } from 'node:http'
import type { AddressInfo } from 'node:net'
import { chromium, expect, type Browser, type FrameLocator, type Locator, type Page } from '@playwright/test'
import { faultless, problemsOf } from '../problems'
import { createAgent, enter, go, RealServer, test } from './server'

test.use({ permissions: ['clipboard-read', 'clipboard-write'] })

const HOME = 'http://casa.exemplo.test'
/** The site the person wrote in the screen, and one they did not. */
const SHOP = 'http://loja.exemplo.test'
const OTHER = 'http://outro.exemplo.test'
const ANSWER = 'Sim, das 9:00 às 13:00.'
const RESTING = 'Não é possível responder agora. Tente novamente mais tarde.'
const FAILED = 'Não foi possível responder agora. Tente novamente.'

const shopPage = (code: string) => `<!doctype html>
<html lang="pt-BR"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Loja Exemplo</title>
<style>:root{color-scheme:light dark}body{margin:0;padding:24px;font:16px/24px system-ui}</style></head>
<body><main><h1>Loja Exemplo</h1><p>Pães e bolos feitos no dia.</p></main>
${code}
</body></html>`

/** Turns the window of a new bot on and copies its code, as the person does. */
async function codeOf(app: Page, daily: string) {
  await createAgent(app, 'Dora')
  const bot = new URL(app.url()).hash
  await app.getByRole('button', { name: 'Mais', exact: true }).click()
  await app.getByRole('button', { name: 'Atender no site' }).click()
  const dialog = app.getByRole('dialog', { name: 'Atender no site' })
  await dialog.getByRole('switch', { name: /^Ativar/ }).check()
  await dialog.getByLabel('Site', { exact: true }).fill(new URL(SHOP).host)
  await dialog.getByLabel('Gasto máximo por dia').fill(daily)
  await dialog.getByRole('button', { name: 'Salvar' }).click()
  await dialog.getByRole('button', { name: 'Copiar o código do site' }).click()
  const code = await app.evaluate(() => navigator.clipboard.readText())
  await app.keyboard.press('Escape')
  return { code, bot }
}

type Site = { server: RealServer; bot: string; visitors: Browser }

/** A server reached by name, a shop with the code on it, and the browser of who visits. */
async function atShop(app: Page, daily: string, run: (site: Site) => Promise<void>) {
  const server = await RealServer.start(undefined, { address: HOME })
  let code = ''
  const shop = createServer((_, response) => response.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' }).end(shopPage(code)))
  let visitors: Browser | undefined
  try {
    await once(shop.listen(0, '127.0.0.1'), 'listening')
    await enter(app, server)
    const made = await codeOf(app, daily)
    code = made.code
    const port = (shop.address() as AddressInfo).port
    const names = { [HOME]: new URL(server.link).port, [SHOP]: port, [OTHER]: port }
    const rules = Object.entries(names).map(([origin, at]) => `MAP ${new URL(origin).host} 127.0.0.1:${at}`)
    visitors = await chromium.launch({
      channel: 'chrome',
      // Held to what a secure site is held to, as these would be with a certificate.
      args: [`--host-resolver-rules=${rules.join(',')}`, `--unsafely-treat-insecure-origin-as-secure=${Object.keys(names).join(',')}`],
    })
    await run({ server, bot: made.bot, visitors })
  } finally {
    await visitors?.close()
    shop.closeAllConnections()
    shop.close()
    await server.remove()
  }
}

async function visit(visitors: Browser, { address = SHOP, width = 1440, height = 900, colorScheme = 'light' as 'light' | 'dark' } = {}) {
  const context = await visitors.newContext({ locale: 'pt-BR', viewport: { width, height }, colorScheme })
  const page = await context.newPage()
  const problems = problemsOf(page)
  await page.goto(address)
  const frame = page.frameLocator('iframe')
  return {
    page,
    problems,
    frame,
    opener: page.getByRole('button', { name: 'Conversar com Dora' }),
    closer: page.getByRole('button', { name: 'Fechar' }),
    field: frame.getByRole('textbox', { name: 'Escreva aqui' }),
    talk: frame.locator('#talk'),
  }
}

/** From the keyboard alone, to what is wanted, within the few places there are. */
async function reach(page: Page, target: Locator, key: 'Tab' | 'Shift+Tab' = 'Tab') {
  for (let step = 0; step < 6; step++) {
    await page.keyboard.press(key)
    if (await target.evaluate((one) => one === document.activeElement)) break
  }
  await expect(target).toBeFocused()
}

type Ear = { heard: string[] }

/** What a screen reader is told from now on: each line added to the part of the window that speaks. */
const listen = (frame: FrameLocator) =>
  frame.locator('#talk').evaluate((talk) => {
    const heard: string[] = []
    ;(window as unknown as Ear).heard = heard
    new MutationObserver((changes) => {
      for (const change of changes) {
        change.addedNodes.forEach((node) => {
          if (!(node as Element).getAttribute?.('aria-hidden')) heard.push(node.textContent ?? '')
        })
      }
    }).observe(talk, { childList: true, subtree: true })
  })

/** How many times `text` was told. Nothing at all when the window was loaded again meanwhile. */
const timesHeard = (frame: FrameLocator, text: string) =>
  frame.locator('#talk').evaluate((_, wanted) => (window as unknown as Ear).heard?.filter((one) => one.includes(wanted)).length, text)

const overflow = (frame: FrameLocator) => frame.locator('body').evaluate(() => document.documentElement.scrollWidth - innerWidth)

// Defects: no X in the window; focus lost on closing; the page loading again on each message, so
// that a screen reader never hears the answer.
test('the window opens, talks and closes by the keyboard alone', async ({ page: app }) => {
  await atShop(app, '100', async ({ visitors }) => {
    const { page, problems, frame, opener, closer, field, talk } = await visit(visitors)

    await reach(page, opener)
    await page.keyboard.press('Enter')
    await expect(frame.getByRole('heading', { name: 'Dora' })).toBeVisible()
    const cross = await closer.boundingBox()
    const frameBox = await page.locator('iframe').boundingBox()
    expect(cross && [cross.width, cross.height]).toEqual([44, 44])
    // Where the design has it: at the top right of the window.
    expect(cross && frameBox && [frameBox.x + frameBox.width - cross.x - cross.width, cross.y - frameBox.y]).toEqual([16, 12])

    await reach(page, closer)
    await reach(page, field)
    await listen(frame)
    await page.keyboard.type('Vocês entregam no sábado? Pode responder devagar.')
    await page.keyboard.press('Enter')
    await expect(talk.locator('.waiting')).toBeVisible()
    await expect(talk.getByText('devagar')).toBeVisible()
    await expect(talk.getByText(ANSWER)).toBeVisible()
    await expect(talk.locator('.waiting')).toHaveCount(0)
    await expect(field).toHaveValue('')
    await expect(field).toBeFocused()
    expect(await timesHeard(frame, ANSWER)).toBe(1)
    expect(await timesHeard(frame, 'devagar')).toBe(1)

    await faultless(page, problems)
    await reach(page, closer, 'Shift+Tab')
    await page.keyboard.press('Enter')
    await expect(page.locator('iframe')).toBeHidden()
    await expect(opener).toBeFocused()

    // And by Escape, from the button itself.
    await page.keyboard.press('Enter')
    await expect(page.locator('iframe')).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(page.locator('iframe')).toBeHidden()
    await expect(opener).toBeFocused()
  })
})

// Defects: what a person answers said again with all the talk, or never shown.
test('a person is called, and what they answer is told once', async ({ page: app }) => {
  await atShop(app, '100', async ({ bot, visitors }) => {
    const { page, problems, frame, opener, field, talk } = await visit(visitors)
    await opener.click()
    await field.fill('Tem pão sem glúten?')
    await field.press('Enter')
    await expect(talk.getByText(ANSWER)).toBeVisible()
    await listen(frame)
    await frame.getByRole('button', { name: 'Falar com uma pessoa' }).click()
    await expect(talk.getByRole('status')).toHaveText('Uma pessoa foi acionada. A resposta aparece aqui.')

    // The person, in the program: away and back, so that the list is asked now.
    await go(app, '#/conversas')
    await go(app, bot)
    await app.getByRole('button', { name: /^Responder: Visitante/ }).click()
    const answering = app.getByRole('dialog', { name: /^Visitante/ })
    await answering.getByRole('textbox', { name: 'Escreva a resposta' }).fill('Temos, sim: às quintas.')
    await answering.getByRole('button', { name: 'Enviar', exact: true }).click()

    await expect(talk.getByText('Temos, sim: às quintas.')).toBeVisible({ timeout: 15_000 })
    await expect(talk.getByText('Uma pessoa', { exact: true })).toBeVisible()
    expect(await timesHeard(frame, 'às quintas')).toBe(1)
    expect(await timesHeard(frame, ANSWER)).toBe(0)
    await expect(talk.getByText(ANSWER)).toHaveCount(1)
    await faultless(page, problems)
  })
})

// Defects: what was typed lost when the bot rests or the server is away; a dead end in the frame;
// the talk gone on reload; a long word that pushes the window sideways.
test('nothing typed is lost when it cannot be answered, and the talk goes on after a reload', async ({ page: app }) => {
  await atShop(app, '0.05', async ({ server, visitors }) => {
    const { page, problems, frame, opener, field, talk } = await visit(visitors)
    await opener.click()
    await field.fill('a'.repeat(1_200))
    await expect(field).toHaveValue('a'.repeat(1_000))
    await field.press('Enter')
    await expect(talk.getByText(ANSWER)).toBeVisible()
    expect(await overflow(frame)).toBeLessThanOrEqual(0)

    await page.reload()
    await opener.click()
    await expect(talk.getByText('a'.repeat(1_000))).toBeVisible()
    await expect(talk.getByText(ANSWER)).toBeVisible()

    // The most of the day was spent by the first answer.
    await field.fill('E no domingo?')
    await field.press('Enter')
    await expect(talk.getByRole('status')).toHaveText(RESTING)
    await expect(field).toHaveValue('E no domingo?')
    await expect(talk.getByText('E no domingo?')).toHaveCount(0)

    await server.stop('SIGTERM')
    await field.press('Enter')
    await expect(talk.getByRole('status')).toHaveText(FAILED)
    await expect(field).toHaveValue('E no domingo?')
    await expect(frame.getByRole('heading', { name: 'Dora' })).toBeVisible()

    await server.run()
    await expect(async () => {
      await field.press('Enter')
      await expect(talk.getByRole('status')).toHaveText(RESTING, { timeout: 2_000 })
    }).toPass()
    // What the browser says of a server that is not there.
    await faultless(page, problems, /net::ERR_/)
  })
})

test('a site the person did not write does not show the window', async ({ page: app }) => {
  await atShop(app, '1', async ({ visitors }) => {
    const { page, problems, frame, opener, closer } = await visit(visitors, { address: OTHER })
    await opener.click()
    await expect.poll(() => problems.join('\n')).toContain('frame-ancestors')
    await expect(frame.getByRole('heading', { name: 'Dora' })).toHaveCount(0)
    // And what was opened is still closed by the X.
    await closer.click()
    await expect(page.locator('iframe')).toBeHidden()
  })
})

test('the window as each screen and each light shows it', async ({ page: app }) => {
  await atShop(app, '100', async ({ visitors }) => {
    for (const [where, width, height] of [['computer', 1440, 900], ['phone', 390, 844]] as const) {
      for (const colorScheme of ['light', 'dark'] as const) {
        const { page, problems, frame, opener, field, talk } = await visit(visitors, { width, height, colorScheme })
        await opener.click()
        await field.fill('Vocês entregam no sábado?')
        await field.press('Enter')
        await expect(talk.getByText(ANSWER)).toBeVisible()
        await page.screenshot({ path: `shots/f402-janela-${where}-${colorScheme}.png` })
        // Defect: the round button stayed dark on a site that went dark, and was not seen on it.
        await expect(opener).toHaveCSS('background-color', colorScheme === 'light' ? 'rgb(16, 18, 20)' : 'rgb(243, 245, 247)')
        // All the window brings to the site of the person, fonts included: under 20 KB.
        const loaded = await frame.locator('html').evaluate(() =>
          [...performance.getEntriesByType('navigation'), ...performance.getEntriesByType('resource')]
            .filter((one) => (one as PerformanceResourceTiming).initiatorType !== 'fetch')
            .map((one) => [new URL(one.name).pathname.replace(/\/s\/[^.]+$/, '/s/…'), (one as PerformanceResourceTiming).decodedBodySize] as const),
        )
        const bytes = loaded.reduce((sum, [, size]) => sum + size, 0)
        console.log(`the window: ${bytes} bytes`, JSON.stringify(loaded))
        expect(bytes).toBeGreaterThan(0)
        expect(bytes).toBeLessThan(20 * 1024)
        await faultless(page, problems)
        await page.context().close()
      }
    }
  })
})
