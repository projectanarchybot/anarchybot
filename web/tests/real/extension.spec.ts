import { once } from 'node:events'
import { cp, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises'
import { createServer, type Server } from 'node:http'
import type { AddressInfo } from 'node:net'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { chromium, expect, type BrowserContext, type Page } from '@playwright/test'
import { SERVICE_SITE } from '../../service'
import { appBar } from '../arranged'
import { begin, createAgent, enter, go, press, RealServer, said, test as base, turnVoiceOn, wavFile } from './server'

/** Where `npm run extension` leaves it. */
const EXTENSION = resolve('dist-extension')

/** A shop with a field of a password, a frame of another site and a bar that imitates ours. */
const shop = (other: string) => `<!doctype html><meta charset="utf-8"><title>Loja da Dora</title>
<h1>Loja da Dora</h1>
<div style="background:#000;color:#fff">Lia está usando esta aba <button type="button">Assumir</button></div>
<button type="button" onclick="hours.textContent = 'Aberto das 9 às 18'">Ver horários</button>
<p id="hours"></p>
<form onsubmit="event.preventDefault()"><label>Senha <input type="password" name="senha"></label></form>
<iframe title="outro" src="${other}/frame"></iframe>`

/** A lesson in video, with captions and without them. */
const LESSONS: Record<string, [type: string, body: string | Buffer]> = {
  '/aula': ['text/html', '<meta charset="utf-8"><title>Aula</title><video src="/aula.wav"><track kind="captions" srclang="pt" src="/aula.vtt"></video>'],
  '/aula-muda': ['text/html', '<meta charset="utf-8"><title>Aula sem legenda</title><video src="/aula.wav"></video>'],
  '/aula.vtt': ['text/vtt', 'WEBVTT\n\n00:00:00.000 --> 00:00:03.000\nBom dia a todos\n'],
  '/aula.wav': ['audio/wav', wavFile(16_000, new Int16Array(16_000 * 20))],
}

type Fixtures = { granted: boolean; sites: { shop: string; other: string; plain: string; lesson: string; mute: string }; browser2: { context: BrowserContext; id: string; trigger(tab: Page): Promise<void> } }

const test = base.extend<Fixtures>({
  // Whether the extension already has the leave a person gives to learn from a site of 127.0.0.1:
  // the question of the browser can be answered by nobody here.
  granted: [false, { option: true }],
  sites: async ({}, use) => {
    // Two hosts of this computer are two sites to the browser.
    let other = ''
    const server: Server = createServer((request, response) => {
      const [type, body] = LESSONS[request.url ?? ''] ?? ['text/html']
      response.writeHead(200, { 'Content-Type': `${type}; charset=utf-8` })
      const pages: Record<string, string> = { '/loja': shop(other), '/frame': 'SEGREDO DO QUADRO', '/horarios': '<meta charset="utf-8"><title>Horários da praça</title>' }
      response.end(body ?? pages[request.url ?? ''] ?? '<title>Fora</title><h1>Outro site</h1>')
    })
    server.listen(0, '127.0.0.1')
    await once(server, 'listening')
    const { port } = server.address() as AddressInfo
    other = `http://localhost:${port}`
    await use({ shop: `http://127.0.0.1:${port}/loja`, other: `${other}/fora`, plain: `http://127.0.0.1:${port}/horarios`, lesson: `http://127.0.0.1:${port}/aula`, mute: `http://127.0.0.1:${port}/aula-muda` })
    server.close()
    server.closeAllConnections()
  },
  browser2: async ({ granted }, use) => {
    const home = await mkdtemp(join(tmpdir(), 'anarchy-chrome-'))
    const context = await chromium.launchPersistentContext(home, {
      channel: 'chrome',
      locale: 'pt-BR',
      // The site of the accounts is never reached from a test.
      args: ['--enable-unsafe-extension-debugging', `--host-resolver-rules=MAP ${new URL(SERVICE_SITE).hostname} ~NOTFOUND`],
      ignoreDefaultArgs: ['--disable-extensions'],
    })
    let path = EXTENSION
    if (granted) {
      path = join(home, 'granted-extension')
      await cp(EXTENSION, path, { recursive: true })
      const file = join(path, 'manifest.json')
      const manifest = JSON.parse(await readFile(file, 'utf8')) as object
      await writeFile(file, JSON.stringify({ ...manifest, host_permissions: ['http://127.0.0.1/*'] }))
    }
    const session = await context.browser()!.newBrowserCDPSession()
    const send = session.send.bind(session) as (method: string, params: object) => Promise<Record<string, unknown>>
    const { id } = (await send('Extensions.loadUnpacked', { path })) as { id: string }
    /** What a click on the icon does: the tab is given to the extension. */
    const trigger = async (tab: Page) => {
      const { targetInfos } = (await send('Target.getTargets', { filter: [{ type: 'tab' }] })) as { targetInfos: { targetId: string; url: string }[] }
      const target = targetInfos.find((one) => one.url === tab.url())
      if (!target) throw new Error(`no tab at ${tab.url()}`)
      await send('Extensions.triggerAction', { id, targetId: target.targetId })
    }
    await use({ context, id, trigger })
    await context.close()
    await rm(home, { recursive: true, force: true, maxRetries: 3, retryDelay: 100 })
  },
})

/** The panel, entered as the person does it: with the page of their server open and the icon clicked on it. */
async function linkedPanel(server: RealServer, { context, id, trigger }: Fixtures['browser2']): Promise<Page> {
  const home = await context.newPage()
  await home.goto(server.link)
  // A server with no bot yet shows its preparing at the root.
  await go(home, '#/configuracoes')
  await expect(appBar(home).getByRole('link', { name: 'Bots' })).toBeVisible()
  const panel = await context.newPage()
  // What goes wrong in the panel is said with the test: its context leaves no trace.
  panel.on('pageerror', (error) => console.log(`panel: ${error}`))
  panel.on('console', (message) => console.log(`panel: ${message.text()}`))
  await panel.goto(`chrome-extension://${id}/panel.html`)
  // The server is in the tab in sight before entering, so that no site is asked for.
  await home.bringToFront()
  await trigger(home)
  await press(panel, 'Entrar com a minha conta')
  // A device is written and a second Chrome is at work: a machine of Windows took over 5 s of it.
  await expect(panel.getByText('Nunca acessa banco')).toBeVisible({ timeout: 20_000 })
  // Left open, its drawing takes the time of the whole test on a machine with no graphics card.
  await home.close()
  return panel
}

/** Gives the tab in sight, asking `task` of the bot, which the fake tool does as written. */
async function ask(panel: Page, task: string): Promise<void> {
  await press(panel, 'Fazer algo nesta aba')
  await panel.getByRole('textbox', { name: 'O que fazer nesta aba' }).fill(task)
  await panel.getByRole('textbox', { name: 'O que fazer nesta aba' }).press('Enter')
}

const bar = (panel: Page) => panel.getByText('Nina está nesta aba')

/** Opens the conversation of the tab in the program and waits for the bot's answer to hold this. */
async function answered(panel: Page, page: Page, text: string): Promise<void> {
  const link = panel.getByRole('link', { name: 'Ver a conversa' })
  await page.goto((await link.getAttribute('href'))!)
  await expect(page.locator('article').last()).toContainText(text)
}

async function giveTab(page: Page, server: RealServer, browser2: Fixtures['browser2'], url: string): Promise<{ tab: Page; panel: Page }> {
  await enter(page, server)
  await createAgent(page, 'Nina')
  const panel = await linkedPanel(server, browser2)
  const tab = await browser2.context.newPage()
  await tab.goto(url)
  await browser2.trigger(tab)
  await expect(panel.getByRole('button', { name: 'Resumir esta página' })).toBeEnabled()
  return { tab, panel }
}

/** Asks for something that only ends when it is stopped, and waits for the bot to be in the tab. */
async function slowlyIn(panel: Page): Promise<void> {
  await ask(panel, 'slow')
  await expect(bar(panel)).toBeVisible()
}

test('the bot reads and acts in the tab given, and never in a password nor another site', async ({ page, server, browser2, sites }) => {
  const { tab, panel } = await giveTab(page, server, browser2, sites.shop)
  await ask(panel, 'all on "Ver horários" browser_click {} && tool browser_read {} && on "Senha" browser_type {"text":"abc"}')
  await expect(tab.getByText('Aberto das 9 às 18')).toBeVisible()
  await answered(panel, page, 'Loja da Dora')
  const answer = page.locator('article').last()
  await expect(answer).toContainText('Aberto das 9 às 18')
  await expect(answer).not.toContainText('SEGREDO DO QUADRO')
  // What only the person types is left to them, in their own tab: no window of the program is asked for.
  await expect(answer).toContainText('in their own tab')
  await expect(tab.locator('input[type=password]')).toHaveValue('')
})

test('the person takes the tab back in the middle of an action, or by using the page', async ({ page, server, browser2, sites }) => {
  const { tab, panel } = await giveTab(page, server, browser2, sites.shop)
  await slowlyIn(panel)
  await press(panel, 'Assumir')
  await expect(bar(panel)).toHaveCount(0)
  await slowlyIn(panel)
  // The bar the page draws is the page: pressing it is using the page.
  await tab.getByRole('button', { name: 'Assumir' }).click()
  await expect(bar(panel)).toHaveCount(0)
})

test('the tab that goes to another site, or is closed, is no longer the bot’s', async ({ page, server, browser2, sites }) => {
  const { tab, panel } = await giveTab(page, server, browser2, sites.shop)
  await slowlyIn(panel)
  await tab.goto(sites.other)
  await expect(bar(panel)).toHaveCount(0)
  await tab.goto(sites.shop)
  await browser2.trigger(tab)
  await slowlyIn(panel)
  await tab.close()
  await expect(panel.getByText('Nina está')).toHaveCount(0)
})

test('a server that goes and comes back, and a device ended in "Acesso"', async ({ page, server, browser2, sites }) => {
  const { panel } = await giveTab(page, server, browser2, sites.shop)
  await server.stop('SIGKILL')
  await expect(panel.getByText('Não foi possível falar com o anarchy')).toBeVisible()
  await server.run()
  await expect(panel.getByText('Não foi possível falar com o anarchy')).toHaveCount(0, { timeout: 20_000 })
  await page.goto(server.link)
  await go(page, '#/configuracoes/dispositivos')
  const row = page.getByRole('listitem').filter({ hasText: 'Extensão do' })
  await row.getByRole('button', { name: 'Encerrar' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Encerrar' }).click()
  await expect(panel.getByRole('heading', { name: 'Seus bots nesta aba' })).toBeVisible()
})

test('a second window takes the tab from the first', async ({ page, server, browser2, sites }) => {
  const { panel } = await giveTab(page, server, browser2, sites.shop)
  await slowlyIn(panel)
  const session = await browser2.context.browser()!.newBrowserCDPSession()
  const opened = browser2.context.waitForEvent('page')
  await session.send('Target.createTarget', { url: `chrome-extension://${browser2.id}/panel.html`, newWindow: true })
  const second = await opened
  // The first load of a page the browser opens by itself may come before it is told its language.
  await second.reload()
  // From the new window, so that it opens there: one of the browser goes to the window in front, which may still be the first.
  const beside = browser2.context.waitForEvent('page')
  await second.evaluate((url) => void window.open(url), sites.other)
  const tab = await beside
  await tab.waitForURL(sites.other)
  await tab.bringToFront()
  await browser2.trigger(tab)
  await slowlyIn(second)
  await expect(bar(panel)).toHaveCount(0)
})

test.describe('learning from what the person browses', () => {
  test.use({ granted: true })

  test('keeps the pages of the chosen site alone, and none with a password', async ({ page, server, browser2, sites }) => {
    await enter(page, server)
    await linkedPanel(server, browser2)
    const options = await browser2.context.newPage()
    await options.goto(`chrome-extension://${browser2.id}/options.html`)
    await options.getByRole('textbox', { name: 'Endereço do site' }).fill(new URL(sites.plain).origin)
    await press(options, 'Aprender com este site')
    await expect(options.getByRole('button', { name: `Parar de aprender com ${new URL(sites.plain).origin}` })).toBeVisible()
    // The ones not to be learned first: once the last is there, they would be too.
    for (const url of [sites.shop, sites.other, sites.plain]) await (await browser2.context.newPage()).goto(url)
    await go(page, '#/listas/Do%20navegador')
    await expect(said(page, 'Horários da praça')).toBeVisible()
    await expect(said(page, 'Loja da Dora')).toHaveCount(0)
    await expect(said(page, 'Fora')).toHaveCount(0)
  })
})

test('the words of a video in the tab given come from its captions, or from its sound, and it is never played', async ({ page, browser2, sites }) => {
  const server = await RealServer.start(undefined, { voice: true })
  try {
    const { tab, panel } = await giveTab(page, server, browser2, sites.lesson)
    await begin(page, 'echo oi')
    await turnVoiceOn(page, 'Ligar')
    await ask(panel, 'tool browser_video {}')
    await answered(panel, page, 'Bom dia a todos')

    const link = panel.getByRole('link', { name: 'Ver a conversa' })
    const first = (await link.getAttribute('href'))!
    await tab.goto(sites.mute)
    await browser2.trigger(tab)
    await ask(panel, 'tool browser_video {}')
    // Until the server says which conversation this is, the link still leads to the one before.
    await expect(link).not.toHaveAttribute('href', first)
    await answered(panel, page, 'Lembra de pagar a conta de luz sexta.')
    expect(await tab.locator('video').evaluate((video: HTMLVideoElement) => video.played.length)).toBe(0)
  } finally {
    await server.remove()
  }
})
