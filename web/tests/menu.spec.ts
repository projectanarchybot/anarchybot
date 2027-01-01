/** The menu of one panel: open, folded, on every width, full of names, and to whoever only reads. */
import { expect, test, type Locator, type Page } from '@playwright/test'
import type { Workspace } from '../src/lib/protocol'
import { appBar, botList, contacts, groupList, itemOf, lineOf, movableApps } from './arranged'
import { Server, workspace } from './imitated'
import { faultless, problemsOf } from './problems'

const foldButton = (page: Page) => page.getByRole('button', { name: 'Recolher o menu' })
const unfoldButton = (page: Page) => page.getByRole('button', { name: 'Expandir o menu' })

test('the open menu has the apps, the channels, the bots and the ways of the person', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=day#/')
  const bar = appBar(page)
  await expect(bar.getByRole('link', { name: 'Início' })).toHaveAttribute('aria-current', 'page')
  // The lists right below are the conversations.
  await expect(bar.getByRole('link', { name: 'Conversas' })).toHaveCount(0)
  await expect(groupList(page)).toBeVisible()
  await expect(botList(page)).toBeVisible()
  await faultless(page, problems)

  await page.getByRole('button', { name: 'Buscar' }).click()
  await expect(page.getByRole('dialog')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(page.getByRole('dialog')).toHaveCount(0)

  for (const [name, address] of [['Convidar pessoas', 'pessoas'], ['Avisos', 'avisos']] as const) {
    // The foot of the menu: a section of the settings names the same places in its column.
    await page.locator('footer').getByRole('link', { name, exact: true }).click()
    await expect(page).toHaveURL(new RegExp(`#/configuracoes/${address}$`))
  }
  await page.locator('footer').getByRole('link', { name: 'Configurações', exact: true }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Configurações' })).toBeVisible()
})

test('folding leaves the bar of apps, and the choice stays on the device', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=day#/')
  await foldButton(page).click()
  await expect(contacts(page)).toHaveCount(0)
  await expect(unfoldButton(page)).toBeFocused()
  await expect(appBar(page).getByRole('link', { name: 'Conversas' })).toBeVisible()
  await faultless(page, problems)

  await page.reload()
  await unfoldButton(page).press('Enter')
  await expect(foldButton(page)).toBeFocused()
  await expect(botList(page)).toBeVisible()

  await foldButton(page).press('Enter')
  // In the folded bar the conversations open the menu again.
  await appBar(page).getByRole('link', { name: 'Conversas' }).click()
  await expect(botList(page)).toBeVisible()
  expect(problems).toEqual([])
})

for (const [width, on, address, open] of [
  [1024, 'Início', '', true],
  [1024, 'the board', 'quadro', false],
  [1280, 'the board', 'quadro', true],
  [1920, 'Início', '', true],
] as const) {
  test(`at ${width} of width the menu starts ${open ? 'open' : 'folded'} on ${on}`, async ({ page }) => {
    const problems = problemsOf(page)
    await page.setViewportSize({ width, height: 800 })
    await page.goto(`/?scene=day#/${address}`)
    await expect(open ? foldButton(page) : unfoldButton(page)).toBeVisible()
    await expect(contacts(page)).toHaveCount(open ? 1 : 0)
    await faultless(page, problems)
  })
}

test('on a narrow window the lists come with the conversations and leave the other pages their room', async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 768 })
  await page.goto('/?scene=day#/quadro')
  await appBar(page).getByRole('link', { name: 'Conversas' }).click()
  await expect(botList(page)).toBeVisible()
  await appBar(page).getByRole('link', { name: 'Quadro' }).click()
  await expect(unfoldButton(page)).toBeVisible()
  await expect(contacts(page)).toHaveCount(0)
})

test('a phone has the channels and the bots on the screen of conversations', async ({ page }) => {
  const problems = problemsOf(page)
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/?scene=day#/conversas')
  await expect(groupList(page)).toBeVisible()
  await expect(botList(page)).toBeVisible()
  await expect(foldButton(page)).toHaveCount(0)
  await faultless(page, problems)
})

test('the apps of the open menu are moved by their menu and by dragging', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=day#/')
  const { bar, app } = await movableApps(page)

  await app('Rotinas').click({ button: 'right' })
  await itemOf(page, 'Subir').click()
  await expect(bar.locator('li > a')).toContainText(['Rotinas', 'Quadro', 'Automações'])
  await app('Fluxos').dragTo(app('Rotinas'), { targetPosition: { x: 30, y: 6 } })
  await expect(bar.locator('li > a')).toContainText(['Fluxos', 'Rotinas', 'Quadro', 'Automações'])
  expect(problems).toEqual([])
})

/** The two copies of its shape behind a bot of the menu. */
const shadowOf = (page: Page, name: string) => lineOf(botList(page), name).locator('.shadow')
/** How each of them turns: whether it does, and how fast. */
const turnsOf = (shadow: Locator) =>
  shadow.evaluate((one) => one.getAnimations({ subtree: true }).flatMap((turn) => (turn instanceof CSSAnimation ? [[turn.playState, turn.playbackRate]] : [])))

test('behind each bot its shape turns by what it is doing, and stands still at rest and with less movement', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=day#/')
  const atWork = shadowOf(page, 'Tobias')
  await expect(atWork).toHaveClass(/\bworking\b/)
  await expect(shadowOf(page, 'Ivo')).toHaveClass(/\bwaiting\b/)
  await expect(shadowOf(page, 'Nina')).toHaveClass(/\bresting\b/)
  // Its name is also one of Tailwind, which would draw a square around the face.
  await expect(atWork).toHaveCSS('box-shadow', 'none')
  await expect.poll(() => turnsOf(atWork)).toEqual([['running', 3], ['running', 3]])
  await expect.poll(() => turnsOf(shadowOf(page, 'Ivo'))).toEqual([['running', 1], ['running', 1]])
  // One that turns keeps the browser drawing at every frame, for as long as the page is open.
  await expect.poll(() => turnsOf(shadowOf(page, 'Nina'))).toEqual([['paused', 1], ['paused', 1]])

  await page.emulateMedia({ reducedMotion: 'reduce' })
  await expect
    .poll(() => page.evaluate(() => document.getAnimations().filter((one) => one instanceof CSSAnimation && one.animationName.endsWith('turn') && one.playState === 'running').length))
    .toBe(0)
  await expect(atWork).toHaveClass(/\bworking\b/)
  expect(problems).toEqual([])
})

test('one that ends while the person looks grows once in blue, and goes back to rest', async ({ page }) => {
  const problems = problemsOf(page)
  const server = await Server.on(page)
  await page.goto('/#/')
  await server.welcome()
  server.answerAll()
  const nina = shadowOf(page, 'Nina')
  await expect(nina).toHaveClass(/\bresting\b/)

  const agents = workspace.agents.map((one) => (one.id === 'nina' ? { ...one, freeSince: Date.now() } : one))
  server.send({ type: 'workspace', workspace: { ...workspace, agents } })
  await expect(nina).toHaveClass(/\bdone\b/)
  await expect(nina).toHaveClass(/\bresting\b/)
  expect(problems).toEqual([])
})

/** Sixty bots and forty channels, with names longer than any line. */
function crowd(): Workspace {
  const agents = Array.from({ length: 60 }, (_, n) => ({
    ...workspace.agents[0]!,
    id: `bot${n}`,
    name: `Bot número ${n} com um nome comprido demais para a linha`,
    role: 'Cuida de um assunto de nome comprido também',
  }))
  const conversations = Array.from({ length: 40 }, (_, n) => ({ id: `g${n}`, title: `canal-de-nome-muito-comprido-sem-nenhum-espaco-${n}`, agentIds: ['bot0', 'bot1'], latest: 'Ontem' }))
  return { ...workspace, agents, conversations }
}

for (const [letters, theme] of [['normal', 'light'], ['larger', 'dark']] as const) {
  test(`with sixty bots and forty channels nothing goes past the menu, ${letters} letters, ${theme}`, async ({ page }) => {
    const problems = problemsOf(page)
    await page.addInitScript((kept) => localStorage.setItem('letters', kept), letters)
    await page.emulateMedia({ colorScheme: theme })
    const server = await Server.on(page)
    await page.goto('/#/')
    await server.welcome(crowd())
    await expect(groupList(page).getByRole('listitem')).toHaveCount(40)
    await expect(botList(page).getByRole('listitem')).toHaveCount(60)
    server.answerAll()
    await botList(page).getByRole('listitem').last().scrollIntoViewIfNeeded()
    // The head and the foot stay where they are while the lists scroll.
    await expect(foldButton(page)).toBeInViewport({ ratio: 1 })
    await expect(page.getByRole('link', { name: 'Configurações', exact: true })).toBeInViewport({ ratio: 1 })
    await page.screenshot({ path: `shots/menu-sessenta-${theme}.png` })
    await faultless(page, problems)
  })
}

test('at twice the zoom the lists are those of a phone, and nothing goes sideways', async ({ page }) => {
  const problems = problemsOf(page)
  await page.setViewportSize({ width: 720, height: 450 })
  const server = await Server.on(page)
  await page.goto('/#/conversas')
  await server.welcome(crowd())
  await expect(botList(page).getByRole('listitem')).toHaveCount(60)
  server.answerAll()
  await faultless(page, problems)
})

test('the menu speaks the language of the person', async ({ page }) => {
  const problems = problemsOf(page)
  await page.addInitScript(() => localStorage.setItem('language', 'en'))
  await page.goto('/?scene=day#/')
  await expect(page.getByRole('list', { name: 'Channels' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Fold the menu' })).toBeVisible()
  await faultless(page, problems)
})

test('who only reads has the menu, without what makes or invites', async ({ page }) => {
  const problems = problemsOf(page)
  await page.goto('/?scene=viewer#/')
  await expect(contacts(page)).toBeVisible()
  await expect(page.getByRole('link', { name: 'Configurações', exact: true })).toBeVisible()
  await expect(page.getByRole('link', { name: 'Convidar pessoas' })).toHaveCount(0)
  await expect(page.getByRole('link', { name: 'Criar bot' })).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Novo canal' })).toHaveCount(0)
  await faultless(page, problems)
})

test('with the day changing, the background of the next day comes with the page open', async ({ page }) => {
  await page.clock.install({ time: '2026-12-24T23:59:00-03:00' })
  const server = await Server.on(page)
  await page.goto('/#/')
  await server.welcome()
  server.send({ type: 'background', background: { way: 'menu', scene: 'sea', hour: true, daily: true, plain: false } })
  const shown = page.locator('[data-scene]')
  await expect(shown).toHaveCount(1)
  const before = (await shown.getAttribute('data-scene'))!
  await page.clock.fastForward('02:00')
  await expect(shown).not.toHaveAttribute('data-scene', before)
})
