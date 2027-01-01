/** The limits of many accounts: who answers now, who comes after, and who rests. */
import { expect, test, type Page } from '@playwright/test'
import { emptySettings } from '../src/lib/demo/settings'
import type { AccountLimit, CliEngine, Settings, TabFrame } from '../src/lib/protocol'
import { openConversation, Server, workspace } from './imitated'

/** A Tuesday afternoon. */
const NOW = new Date('2026-12-22T14:33:00-03:00').getTime()
const HOUR = 60 * 60_000

const window = (hours: number, usedPercent: number, resetsAt = NOW + hours * HOUR) => ({ minutes: hours * 60, usedPercent, resetsAt, seenAt: NOW })

function account(id: string, more: Partial<AccountLimit> = {}): AccountLimit {
  const windows = [window(5, 20), window(168, 12)]
  return { id, engine: 'claude', name: id, plan: 'max', inUse: false, state: 'fine', windows, ...more } as AccountLimit
}

const resting = (id: string, engine: CliEngine = 'claude') =>
  account(id, { engine, state: 'limited', until: NOW + 2 * HOUR, windows: [window(5, 100), window(168, 58)] } as Partial<AccountLimit>)

const NAMES = ['Pessoal', 'Trabalho', 'Estudos', 'Loja', 'Reserva', 'Casa']

/** So many accounts: one of each tool in use, one in seven at its limit, the others in line. */
function many(count: number): AccountLimit[] {
  return Array.from({ length: count }, (_, index) => {
    const name = NAMES[index] ?? `Conta ${index + 1}`
    const engine: CliEngine = index % 3 === 1 ? 'codex' : 'claude'
    if (index < 2) return account(name, { engine, inUse: true })
    return index % 7 === 6 ? resting(name, engine) : account(name, { engine })
  })
}

const service: AccountLimit = { id: 'router', name: 'OpenRouter', address: 'https://openrouter.ai/api/v1', inUse: true, state: 'fine', windows: [], spentUsd: 4.1 }

function settingsOf(accounts: AccountLimit[]): Settings {
  const tools = accounts.flatMap(({ id, engine, name, inUse, keyEnd }) =>
    engine ? [{ id, engine, name, chosen: inUse || undefined, account: keyEnd ? ('key' as const) : ('login' as const), keyEnd }] : [],
  )
  return { ...emptySettings, accounts: tools }
}

/** The server answering with these accounts, whatever is asked of them. */
function answering(server: Server, accounts: () => AccountLimit[]): void {
  server.answerAll((frame: TabFrame) => {
    if (frame.type === 'accountLimits') return { accountLimits: accounts() }
    if (['settings', 'useAccount', 'moveAccount', 'setAccountChoices'].includes(frame.type)) return { settings: settingsOf(accounts()) }
    return {}
  })
}

async function open(page: Page, accounts: () => AccountLimit[], address = '/#/'): Promise<Server> {
  await page.clock.setFixedTime(NOW)
  const server = await Server.on(page)
  await page.goto(address)
  await server.welcome(workspace)
  answering(server, accounts)
  return server
}

const dialog = (page: Page) => page.getByRole('dialog', { name: 'Limites das contas' })
const foot = (page: Page) => page.getByRole('button', { name: /Limite do (Claude|Codex)/ })
const sideways = (page: Page) => page.evaluate(() => [...document.querySelectorAll('dialog, main')].some((one) => one.scrollWidth > one.clientWidth))

/** The accounts of the approved drawing, under invented names. */
const drawing = (): AccountLimit[] => [
  account('Pessoal', { inUse: true, windows: [window(5, 20), { ...window(168, 75), runsOutAt: NOW + 24 * HOUR }] }),
  account('Trabalho', { engine: 'codex', inUse: true, plan: 'pro', windows: [window(5, 25), window(168, 10)] }),
  account('Trabalho 2', { name: 'Trabalho', windows: [window(5, 0), window(168, 12)] }),
  account('Loja', { windows: [window(5, 36), window(168, 29)] }),
  account('Reserva', { windows: [{ minutes: 300, usedPercent: 0, seenAt: NOW }, { minutes: 10_080, usedPercent: 0, seenAt: NOW }] }),
  account('Casa', { windows: [window(5, 8), window(168, 60)] }),
  account('Loja 2', { engine: 'codex', name: 'Loja', windows: [window(5, 52), { ...window(168, 88), runsOutAt: NOW + HOUR }] }),
  resting('Estudos'),
  { ...resting('Pessoal 2', 'codex'), name: 'Pessoal' },
  account('Chave', { keyEnd: '4f2a', spentUsd: 1.2, windows: [] }),
  service,
]

for (const theme of ['light', 'dark'] as const) {
  test(`the foot of the menu and the window show ten accounts in line, ${theme}`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: theme, reducedMotion: 'reduce' })
    await open(page, drawing)
    await expect(foot(page).first()).toContainText('Depois, Trabalho')
    // As in the drawing, no name at the foot of the menu is cut.
    const cut = await foot(page).locator('.truncate').evaluateAll((all) => all.filter((one) => one.scrollWidth > one.clientWidth).map((one) => one.textContent))
    expect(cut).toEqual([])
    await page.screenshot({ path: `shots/limits-line-menu-${theme}.png` })

    await foot(page).first().click()
    await expect(dialog(page)).toContainText('respondem os seus bots')
    await expect(dialog(page)).toContainText('Em espera')
    await page.screenshot({ path: `shots/limits-line-1440-${theme}.png` })
  })

  test(`on a phone the accounts in line fit its width, ${theme}`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: theme, reducedMotion: 'reduce' })
    await page.setViewportSize({ width: 390, height: 844 })
    await open(page, drawing, '/#/limites')
    await expect(page.getByRole('main')).toContainText('Em espera')
    expect(await sideways(page)).toBe(false)
    // What is left of a window stays on one line with its name.
    const week = page.getByRole('main').getByText(/^Sem\./).first()
    expect((await week.boundingBox())!.height).toBeLessThan(24)
    await page.screenshot({ path: `shots/limits-line-390-${theme}.png` })
    await page.getByRole('button', { name: 'Adicionar conta' }).scrollIntoViewIfNeeded()
    await page.screenshot({ path: `shots/limits-line-390-end-${theme}.png` })
  })
}

for (const count of [1, 2, 10, 25]) {
  test(`with ${count} accounts each has its place`, async ({ page }) => {
    const accounts = many(count)
    await open(page, () => accounts)
    await expect(foot(page)).toHaveCount(Math.min(count, 2))
    if (count < 3) await expect(foot(page).first()).not.toContainText('Depois')
    await foot(page).first().click()
    const restingCount = accounts.filter((one) => one.state === 'limited').length
    await expect(dialog(page).getByRole('button', { name: /Opções de/ })).toHaveCount(Math.max(0, count - 2 - restingCount))
    await expect(dialog(page).getByRole('heading', { name: /^Depois/ })).toHaveCount(count > 2 ? 1 : 0)
    await expect(dialog(page).getByRole('heading', { name: /^Em espera/ })).toHaveCount(restingCount > 0 ? 1 : 0)
    expect(await sideways(page)).toBe(false)
  })
}

test('long names are cut short, and nothing goes sideways', async ({ page }) => {
  const name = 'Uma conta com um nome muito comprido, que não cabe inteiro em linha nenhuma desta janela'
  const accounts = [account('a', { name, inUse: true }), account('b', { name }), { ...resting('c'), name }]
  await page.setViewportSize({ width: 390, height: 844 })
  await open(page, () => accounts, '/#/limites')
  await expect(page.getByRole('main')).toContainText('Em espera')
  expect(await sideways(page)).toBe(false)
  await page.screenshot({ path: 'shots/limits-line-long-names.png' })
})

test('all resting, none signed in, unknown limits and only a key are each said', async ({ page }) => {
  let accounts = [{ ...resting('Pessoal'), inUse: true }, resting('Trabalho'), resting('Loja')]
  await open(page, () => accounts)
  await foot(page).first().click()
  const main = dialog(page).getByRole('region', { name: 'Claude, Pessoal' })
  await expect(main).toContainText('Volta às 16:33')
  await expect(main.getByRole('button', { name: /^Usar .* agora$/ })).toHaveCount(0)
  await expect(dialog(page).getByRole('button', { name: /Opções de/ })).toHaveCount(0)

  const again = () => dialog(page).getByRole('button', { name: 'Verificar novamente' }).click()
  accounts = [account('Pessoal', { inUse: true, state: 'signedOut', windows: [] }), account('Loja', { state: 'signedOut', windows: [] })]
  await again()
  await expect(main).toContainText('Sem login')
  await expect(dialog(page).getByRole('button', { name: /\d\s*Claude, Loja/ })).toContainText('Sem login')

  accounts = [account('Pessoal', { inUse: true, state: 'unknown', windows: [] }), account('Loja', { state: 'unknown', windows: [] })]
  await again()
  await expect(main).toContainText('Quanto resta não está disponível.')
  await expect(dialog(page).getByRole('button', { name: /\d\s*Claude, Loja/ })).toContainText('—')

  accounts = [account('Pessoal', { inUse: true, keyEnd: '4f2a', spentUsd: 1.2, windows: [] })]
  await again()
  await expect(main).toContainText(/US\$\s1,20/)
  await expect(main).toContainText('Chave com final 4f2a')
})

test('the order is changed by the keys, told aloud, and the focus stays on the line', async ({ page }) => {
  let accounts = drawing()
  const server = await open(page, () => accounts)
  await foot(page).first().click()
  const more = dialog(page).getByRole('button', { name: 'Opções de Claude, Loja' })
  await more.focus()
  await page.keyboard.press('Enter')
  const up = page.getByRole('button', { name: 'Subir' })
  await expect(up).toBeVisible()
  accounts = [...accounts.slice(0, 2), ...accounts.slice(2, 4).reverse(), ...accounts.slice(4)]
  await up.focus()
  await page.keyboard.press('Enter')

  expect(await server.next('moveAccount')).toMatchObject({ id: 'Loja', before: 'Trabalho 2' })
  await expect(page.getByRole('status').filter({ hasText: 'Loja: o primeiro da lista' })).toHaveCount(1)
  await expect(more).toBeFocused()
  await expect(dialog(page).getByRole('list', { name: 'Limite do Claude' }).getByRole('listitem').first()).toContainText('Loja')
})

test('at the limit the next of the order is taken up only when the person says', async ({ page }) => {
  const accounts = [{ ...resting('Pessoal'), inUse: true }, account('Trabalho'), account('Chave', { keyEnd: '4f2a', spentUsd: 0, windows: [] })]
  const server = await open(page, () => accounts)
  await foot(page).first().click()
  const goOn = dialog(page).getByRole('switch', { name: /Continuar pela chave no limite/ })
  await expect(goOn).not.toBeChecked()
  await goOn.click()
  expect(await server.next('setAccountChoices')).toMatchObject({ autoSwitch: true })

  await dialog(page).getByRole('button', { name: 'Usar Trabalho agora' }).click()
  expect(await server.next('useAccount')).toMatchObject({ id: 'Trabalho' })
})

test('with no key there is nothing to go on by itself', async ({ page }) => {
  await open(page, () => [account('Pessoal', { inUse: true }), account('Trabalho')])
  await foot(page).first().click()
  await expect(dialog(page)).toContainText('respondem os seus bots')
  await expect(dialog(page).getByRole('switch')).toHaveCount(0)
})

test('the conversation stopped at a limit offers the next account', async ({ page }) => {
  await page.clock.setFixedTime(NOW)
  const server = await openConversation(page)
  answering(server, () => [{ ...resting('Pessoal'), inUse: true }, account('Trabalho')])
  server.activities({ agentId: 'nina', state: 'failed', kind: 'quotaExceeded', message: 'limit', resetsAt: NOW + HOUR })
  await page.getByRole('button', { name: 'Usar Trabalho agora' }).click()
  expect(await server.next('useAccount')).toMatchObject({ id: 'Trabalho' })
})
