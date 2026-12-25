import { spawn, type ChildProcess } from 'node:child_process'
import { openNewConversation } from '../organize'
import { makeBot, pastAccount } from '../preparing'
import { once } from 'node:events'
import { copyFile, mkdir, mkdtemp, rm, symlink, writeFile } from 'node:fs/promises'
import { createServer, type AddressInfo } from 'node:net'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { createInterface } from 'node:readline'
import { test as base, expect, type Browser, type BrowserContext, type Page } from '@playwright/test'
import { botCard } from '../arranged'

/** Where cargo leaves the programs. */
export const PROGRAMS = resolve(process.env.PROGRAMS ?? '../target/debug')

/** Has a fake program under the name of one it stands for. A link takes a right not everyone has there. */
const install = (home: string, tool: string, fake = 'fake-cli'): Promise<void> =>
  process.platform === 'win32'
    ? copyFile(join(PROGRAMS, `${fake}.exe`), join(home, `${tool}.exe`))
    : symlink(join(PROGRAMS, fake), join(home, tool))

/** A port nothing listens on. */
async function freePort(): Promise<string> {
  const probe = createServer().listen(0, '127.0.0.1')
  await once(probe, 'listening')
  const { port } = probe.address() as AddressInfo
  probe.close()
  return String(port)
}

/** The program people run, with the fake tools in place of Claude Code and Codex, in a home folder of its own. */
export class RealServer {
  readonly home: string
  /** What to open in the browser. */
  link = ''
  /** What can be typed instead. */
  code = ''
  #process: ChildProcess | undefined
  #port = '0'
  /** Where the files of the screen come from, when not from inside the program. */
  #web: string | undefined
  /** The program that hears and speaks, when the test is of it. */
  #voice: string | undefined
  /** The program of the private network, when the test is of it. */
  #tailscale: string | undefined
  /** Where people reach the server, when the test is of what a link opens. */
  #address: string | undefined
  /** Keeps the home folder of who runs the test, where the computer looks for what starts with it. */
  #ownHome = false

  private constructor(home: string) {
    this.home = home
  }

  static async start(web?: string, { voice = false, tailscale = false, tools = true, ownHome = false, address = '' } = {}): Promise<RealServer> {
    const server = new RealServer(await mkdtemp(join(tmpdir(), 'anarchy-')))
    server.#web = web
    server.#ownHome = ownHome
    server.#address = address
    if (voice) server.#voice = join(PROGRAMS, 'fake-voice')
    await mkdir(join(server.home, 'loja/src'), { recursive: true })
    await mkdir(join(server.home, 'site/.git'), { recursive: true })
    for (const tool of tools ? ['claude', 'codex'] : []) {
      await install(server.home, tool)
      // The mark by which the fake tool knows it has an account.
      await writeFile(join(server.home, `${tool}.signed-in`), '')
    }
    if (tailscale) {
      server.#tailscale = join(server.home, 'tailscale')
      await install(server.home, 'tailscale', 'fake-tailscale')
      await writeFile(join(server.home, 'tailscale.json'), JSON.stringify({ name: 'casa.exemplo.ts.net' }))
    }
    // Where the sign-in of Codex cannot be shared, the server has one of its own.
    if (tools && process.platform === 'win32') {
      await mkdir(join(server.home, 'data/codex'), { recursive: true })
      await writeFile(join(server.home, 'data/codex/signed-in'), '')
    }
    await server.run()
    return server
  }

  /** Starts the program, over what a previous run left and at the same address. */
  async run(): Promise<void> {
    const at = (name: string) => join(this.home, name)
    // With an address of the web, the printed link does not say where this machine answers.
    if (this.#address && this.#port === '0') this.#port = await freePort()
    const options = { port: this.#port, data: at('data'), project: at('loja'), claude: at('claude'), codex: at('codex'), ...(this.#web && { web: this.#web }), ...(this.#voice && { voice: this.#voice }), ...(this.#tailscale && { tailscale: this.#tailscale }), ...(this.#address && { address: this.#address }) }
    const args = Object.entries(options).flatMap(([name, value]) => [`--${name}`, value])
    // What starts with Windows runs only a short line: the rest is written where the server reads
    // it every time, as a person with much of it would.
    if (this.#ownHome && process.platform === 'win32') {
      await mkdir(at('data'), { recursive: true })
      await writeFile(join(at('data'), 'options.txt'), args.join('\n'))
    }
    const program = spawn(
      join(PROGRAMS, 'anarchy-bot'),
      args,
      { env: { ...process.env, ...(!this.#ownHome && { HOME: this.home, USERPROFILE: this.home }) }, stdio: ['ignore', 'pipe', 'inherit'] },
    )
    this.#process = program
    this.code = ''
    const said = createInterface({ input: program.stdout })
    // Read on after that: a program that starts itself again says where it is once more.
    await new Promise<void>((found, ended) => {
      said.on('line', (line) => {
        this.link = /^Open (http:\S+)$/.exec(line)?.[1] ?? this.link
        const code = /^or enter the code (\d{6})$/.exec(line)?.[1]
        if (code === undefined) return
        this.code = code
        if (this.#address) this.link = this.link.replace(this.#address, `http://127.0.0.1:${this.#port}`)
        else this.#port = new URL(this.link).port
        found()
      })
      said.on('close', () => ended(new Error('the server ended before saying where it is')))
    })
  }

  /** `SIGTERM` asks it to end in order; `SIGKILL` is a crash. */
  async stop(signal: 'SIGTERM' | 'SIGKILL'): Promise<number | null> {
    const program = this.#process
    if (!program || program.exitCode !== null) return program?.exitCode ?? null
    const ended = once(program, 'exit') as Promise<[number | null]>
    program.kill(signal)
    return (await ended)[0]
  }

  /** `anarchy-bot restore`, as a person types it, with everything it says. */
  async restore(file: string): Promise<{ code: number | null; said: string }> {
    const program = spawn(join(PROGRAMS, 'anarchy-bot'), ['restore', file, '--data', join(this.home, 'data')], {
      stdio: ['ignore', 'pipe', 'pipe'],
    })
    let said = ''
    for (const stream of [program.stdout, program.stderr]) stream.on('data', (piece) => (said += String(piece)))
    const [code] = (await once(program, 'close')) as [number | null]
    return { code, said }
  }

  async remove(): Promise<void> {
    await this.stop('SIGKILL')
    // Windows holds a folder for a moment after the processes in it were killed.
    await rm(this.home, { recursive: true, force: true, maxRetries: 3, retryDelay: 100 })
  }
}

export const test = base.extend<{ server: RealServer }>({
  server: async ({}, use) => {
    const server = await RealServer.start()
    await use(server)
    await server.remove()
  },
})

/** Follows the link and turns the advanced mode on: a new server begins with the simple screens. */
export async function enter(page: Page, server: RealServer): Promise<void> {
  await page.goto(server.link)
  await page.evaluate(() => (location.hash = '#/configuracoes'))
  await page.getByRole('switch', { name: 'Modo avançado' }).check()
  await expect(page.getByRole('link', { name: 'Bots' })).toBeVisible()
  await page.goto(`${new URL(server.link).origin}/#/conversas`)
}

/** A conversation with a bot on a server that hears, its voice turned on. */
export async function talkingTo(page: Page, server: RealServer): Promise<void> {
  await enter(page, server)
  await createAgent(page, 'Nina')
  await begin(page, 'echo oi')
  await turnVoiceOn(page, 'Falar')
}

/** A conversation with Nina, whose first message is `request`, once its answer is whole. */
export async function talking(page: Page, server: RealServer, request: string): Promise<void> {
  await enter(page, server)
  await createAgent(page, 'Nina')
  await begin(page, request)
  await settled(page, 2)
}

/** A WAV file of 16-bit sound of one channel, recorded at `rate`. */
export function wavFile(rate: number, sound: Int16Array): Buffer {
  const head = Buffer.alloc(44)
  head.write('RIFF', 0)
  head.writeUInt32LE(36 + sound.byteLength, 4)
  head.write('WAVEfmt ', 8)
  for (const [at, value] of [[16, 16], [24, rate], [28, 2 * rate]] as const) head.writeUInt32LE(value, at)
  for (const [at, value] of [[20, 1], [22, 1], [32, 2], [34, 16]] as const) head.writeUInt16LE(value, at)
  head.write('data', 36)
  head.writeUInt32LE(sound.byteLength, 40)
  return Buffer.concat([head, Buffer.from(sound.buffer)])
}

/** Turns the voice on from the button that first asks for it. */
export async function turnVoiceOn(page: Page, button: string): Promise<void> {
  await page.getByRole('button', { name: button }).click()
  const dialog = page.getByRole('dialog', { name: 'Voz' })
  await dialog.getByRole('button', { name: 'Baixar e ligar' }).click()
  await expect(dialog.getByText('A voz está ligada.')).toBeVisible()
  await dialog.getByRole('button', { name: 'Voltar' }).click()
}

/** The preparing of a new server, up to its first bot, `Lia`, which is the main one. */
export async function meetAssistant(page: Page, server: RealServer): Promise<void> {
  await page.goto(server.link)
  await pastAccount(page)
  await makeBot(page, 'Lia')
  await expect(composer(page)).toBeVisible()
}

/** Presses the button of exactly this name. */
export const press = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).click()
export const said = (page: Page, text: string) => page.getByText(text, { exact: true })
/** Goes to a screen without loading the page again. */
export const go = (page: Page, hash: string) => page.evaluate((to) => (location.hash = to), hash)

export const composer = (page: Page) => page.getByRole('textbox', { name: 'Peça, anote ou pergunte' })

/** Writes the form of a new routine, not yet saved. */
export async function writeRoutine(page: Page, name: string, task: string): Promise<void> {
  await page.evaluate(() => (location.hash = '#/rotinas/nova'))
  await page.getByRole('textbox', { name: 'Nome da rotina' }).fill(name)
  await page.getByRole('textbox', { name: 'O que fazer' }).fill(task)
}

/** Makes a bot and waits for it to be saved. It answers by `program`, when given, and opens pages with `web`. */
export async function createAgent(page: Page, name: string, { program, web = false, calendar = false }: { program?: string; web?: boolean; calendar?: boolean } = {}): Promise<void> {
  await page.evaluate(() => (location.hash = '#/agentes/novo'))
  await page.getByRole('textbox', { name: 'Nome' }).fill(name)
  if (program) await page.getByRole('radio', { name: program }).check()
  if (web) await page.getByRole('switch', { name: /Abrir páginas/ }).check()
  if (calendar) await page.getByRole('switch', { name: /^Agenda/ }).check()
  await page.getByRole('button', { name: 'Salvar' }).click()
  await expect(botCard(page, name)).toHaveAttribute('aria-current', 'page')
}

/** Opens the dialog of a new conversation, which is offered beside the contacts. */
export async function startNew(page: Page): Promise<void> {
  await page.evaluate(() => (location.hash = '#/conversas'))
  await openNewConversation(page)
}

/** Nina, with Lia made before: the first bot of a person is the main one, neither hidden nor marked. */
export async function enterBesideMain(page: Page, server: RealServer): Promise<void> {
  await enter(page, server)
  await createAgent(page, 'Lia')
  await createAgent(page, 'Nina')
  // The page of a bot has no contacts: the menus of the bots are with them.
  await page.evaluate(() => (location.hash = '#/conversas'))
}

export async function begin(page: Page, request: string): Promise<void> {
  await startNew(page)
  await sendFirst(page, request)
}

/** Sends the first message from the dialog of a new conversation, which is open. */
export async function sendFirst(page: Page, request: string): Promise<void> {
  const dialog = page.getByRole('dialog', { name: 'Nova conversa' })
  await dialog.getByRole('textbox', { name: 'O que você precisa' }).fill(request)
  await page.keyboard.press('Enter')
  await expect(dialog).toHaveCount(0)
}

/** There are `count` messages, and the server said that each is whole. */
export async function settled(page: Page, count: number): Promise<void> {
  // Asked at once: what stands for an answer goes away before the answer comes, and the mark after
  // the words leaves in any pause of who writes.
  await expect(page.locator('article:not([data-open])')).toHaveCount(count)
}

export async function say(page: Page, text: string): Promise<void> {
  await composer(page).fill(text)
  await composer(page).press('Enter')
}

/** Nina is in the middle of an answer that only ends when it is stopped. */
export async function slowly(page: Page, server: RealServer): Promise<void> {
  await enter(page, server)
  await createAgent(page, 'Nina')
  await begin(page, 'slow')
  await expect(page.locator('article').last()).toContainText('...')
}

/** Another browser, in by this link under this name. */
export async function joined(browser: Browser, link: string, name: string): Promise<{ context: BrowserContext; page: Page }> {
  const context = await browser.newContext()
  const page = await context.newPage()
  await page.goto(link)
  await page.getByRole('textbox', { name: 'Nome' }).fill(name)
  await page.getByRole('button', { name: 'Entrar' }).click()
  await expect(page).not.toHaveURL(/invite/)
  return { context, page }
}

/** The link of an invitation for one person, made where the people are. */
export async function invitation(page: Page, address: string): Promise<string> {
  await page.getByRole('textbox', { name: 'Nome ou e-mail' }).fill(address)
  await page.getByRole('button', { name: 'Criar convite' }).click()
  return (await page.locator('code', { hasText: '#invite=' }).textContent()) ?? ''
}

/** Invites Bia from the settings of the owner, who comes in by the link in a browser of their own. */
export async function bringIn(page: Page, browser: Browser): Promise<{ bia: Page; context: BrowserContext }> {
  await page.evaluate(() => (location.hash = '#/configuracoes/pessoas'))
  const { context, page: bia } = await joined(browser, await invitation(page, 'bia@exemplo.com'), 'Bia')
  return { bia, context }
}
