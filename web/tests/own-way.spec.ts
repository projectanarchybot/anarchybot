/** The program as each person has it: keys, the screen it opens on, the home screen and what goes with them. */

import { expect, test, type Page } from '@playwright/test'
import { botList, FINGER, lineOf, moreOf } from './arranged'
import { photographed } from './photos'
import { problemsOf } from './problems'

const greeting = (page: Page) => page.getByRole('heading', { level: 1 })
const dialog = (page: Page, name: string) => page.getByRole('dialog', { name })
const card = (page: Page) => page.getByRole('region', { name: 'Preferências' })
const firstSteps = (page: Page) => page.getByRole('region', { name: 'Primeiros passos' })

async function home(page: Page, scene = 'still') {
  await page.goto(`/?scene=${scene}`)
  await expect(greeting(page)).toBeVisible()
}

async function arranging(page: Page) {
  await page.getByRole('button', { name: 'Mais opções do Início' }).click()
  await page.getByRole('button', { name: 'Editar o Início' }).click()
  const open = dialog(page, 'Seu Início')
  await expect(open).toBeVisible()
  // It rises into place: what is measured meanwhile is not where a pointer lands afterwards.
  await open.evaluate((element) => Promise.all(element.getAnimations({ subtree: true }).map((one) => one.finished)))
  return { open, rows: open.getByRole('listitem') }
}

const save = (page: Page) => dialog(page, 'Seu Início').getByRole('button', { name: 'Salvar' }).click()

async function keysOpen(page: Page) {
  await page.keyboard.press('?')
  const open = dialog(page, 'Atalhos')
  await expect(open).toBeVisible()
  return open
}

async function dropOn(page: Page, bot: string) {
  // The line takes files once what arranges it has come, which its button shows.
  await expect(moreOf(page, bot)).toBeAttached()
  await lineOf(botList(page), bot).evaluate((row) => {
    const dataTransfer = new DataTransfer()
    dataTransfer.items.add(new File(['conteudo'], 'nota.txt', { type: 'text/plain' }))
    for (const type of ['dragover', 'drop']) row.dispatchEvent(new DragEvent(type, { dataTransfer, bubbles: true, cancelable: true }))
  })
}

/** Keeps the page of the routines from arriving until the returned function is called. Set before the app is opened, which brings it when idle. */
async function holdRoutines(page: Page): Promise<() => void> {
  let release = () => {}
  const released = new Promise<void>((done) => (release = done))
  await page.route('**/assets/RoutinesPage-*.js', async (route) => {
    await released
    await route.continue()
  })
  return release
}

const goTo = (page: Page, address: string) => page.evaluate((hash) => (location.hash = hash), address)
const coming = (page: Page) => page.locator('[data-coming]')

test('a key is changed, and then does what the old one did', async ({ page }) => {
  const problems = problemsOf(page)
  await home(page)
  const keys = await keysOpen(page)
  await keys.getByRole('button', { name: 'Trocar a tecla de Buscar' }).click()
  await expect(keys.getByRole('status')).toContainText('Pressione a nova tecla')

  await page.keyboard.press('n')
  await expect(keys.getByRole('status')).toHaveText('Essa tecla já é de Anotar.')
  await page.keyboard.press('Control+t')
  await expect(keys.getByRole('status')).toContainText('O navegador usa essa tecla')
  await page.keyboard.press('Control+j')
  await expect(keys.getByRole('listitem').filter({ hasText: 'Buscar' }).locator('kbd')).toHaveText(['Ctrl', 'J'])

  await page.keyboard.press('Escape')
  await expect(keys).toHaveCount(0)
  const search = page.getByRole('combobox', { name: 'Buscar nas conversas' })
  await page.keyboard.press('Control+k')
  await expect(search).toHaveCount(0)
  await page.keyboard.press('Control+j')
  await expect(search).toBeVisible()
  expect(problems).toEqual([])
})

test('Escape gives up a key being changed, and only then closes', async ({ page }) => {
  await home(page)
  const keys = await keysOpen(page)
  const change = keys.getByRole('button', { name: 'Trocar a tecla de Anotar' })
  await change.click()
  await page.keyboard.press('Escape')
  await expect(change).toHaveAttribute('aria-pressed', 'false')
  await expect(keys).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(keys).toHaveCount(0)
})

test('the screen chosen is the one entering leads to', async ({ page }) => {
  await page.goto('/?scene=still#/configuracoes/dispositivos')
  await card(page).getByRole('combobox', { name: 'Abrir em' }).selectOption({ label: 'Conversas' })
  await expect(card(page).getByRole('combobox', { name: 'Abrir em' })).toHaveValue('conversas')
  await page.goto('/?scene=still')
  await expect(page).toHaveURL(/#\/conversas$/)
})

test('the search of the settings finds the card', async ({ page }) => {
  await page.goto('/?scene=still#/configuracoes')
  await page.getByRole('searchbox', { name: 'Buscar nas configurações' }).fill('atalhos')
  await page.getByRole('button', { name: /^Preferências/ }).click()
  await expect(card(page)).toBeFocused()
})

test('the sounds are off until turned on, and one is heard then', async ({ page }) => {
  await page.addInitScript(() => {
    const heard = window as unknown as { notes: number }
    heard.notes = 0
    const nothing = { connect: (to: unknown) => to, start: () => {}, stop: () => {}, frequency: { value: 0 } }
    const gain = { setValueAtTime: () => {}, linearRampToValueAtTime: () => {}, exponentialRampToValueAtTime: () => {} }
    window.AudioContext = class {
      currentTime = 0
      destination = {}
      resume = () => Promise.resolve()
      createOscillator = () => {
        heard.notes += 1
        return { ...nothing }
      }
      createGain = () => ({ gain, connect: (to: unknown) => to })
    } as unknown as typeof AudioContext
  })
  await page.goto('/?scene=still#/configuracoes/avisos')
  const sounds = page.getByRole('region', { name: 'Som de conclusão' })
  await expect(sounds.getByRole('radio', { name: 'Nenhum' })).toBeChecked()
  await sounds.getByRole('radio', { name: 'Sino' }).click()
  await expect(sounds.getByRole('radio', { name: 'Sino' })).toBeChecked()
  await expect.poll(() => page.evaluate(() => (window as unknown as { notes: number }).notes)).toBe(2)
})

test('a card of the home screen is hidden, and brought back as it was', async ({ page }) => {
  const problems = problemsOf(page)
  await home(page, 'days')
  await expect(firstSteps(page)).toBeVisible()
  let { open, rows } = await arranging(page)
  await open.getByRole('switch', { name: 'Mostrar Primeiros passos' }).click()
  await save(page)
  await expect(open).toHaveCount(0)
  await expect(firstSteps(page)).toHaveCount(0)

  ;({ open, rows } = await arranging(page))
  // The hidden ones go to the end, with nothing to move them by.
  await expect(rows.last()).toHaveText('Primeiros passos')
  await expect(rows.last().getByRole('button')).toHaveCount(0)
  await open.getByRole('button', { name: 'Como era' }).click()
  await save(page)
  await expect(firstSteps(page)).toBeVisible()
  expect(problems).toEqual([])
})

// Catches names cut short beside the arrows, which leave no telling one card from another.
test('on a phone every card is named in full', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await home(page, 'days')
  const { rows } = await arranging(page)
  const cut = await rows.locator('> span:not([class*="flex-none"])').evaluateAll((names) => names.filter((name) => name.scrollWidth > name.clientWidth).map((name) => name.textContent))
  expect(cut).toEqual([])
})

test('the keyboard alone puts the cards in order, and closing keeps nothing', async ({ page }) => {
  await home(page, 'days')
  let { open, rows } = await arranging(page)
  const down = open.getByRole('button', { name: 'Descer Fluxos em andamento' })
  await down.press('Enter')
  await expect(rows.nth(1)).toHaveText('Fluxos em andamento')
  await expect(down).toBeFocused()
  await expect(open.getByRole('status')).toHaveText('Fluxos em andamento: posição 2')

  await page.keyboard.press('Escape')
  await expect(open).toHaveCount(0)
  ;({ open, rows } = await arranging(page))
  await expect(rows.first()).toHaveText('Fluxos em andamento')
})

test('a card is dragged by the mouse to another place, and stays there', async ({ page }) => {
  await home(page, 'days')
  let { open, rows } = await arranging(page)
  const from = (await rows.nth(0).boundingBox())!
  const to = (await rows.nth(1).boundingBox())!
  await page.mouse.move(from.x + 80, from.y + from.height / 2)
  await page.mouse.down()
  await page.mouse.move(to.x + 80, to.y + to.height * 0.8, { steps: 6 })
  await page.mouse.up()
  await expect(rows.nth(1)).toHaveText('Fluxos em andamento')
  await save(page)
  await expect(open).toHaveCount(0)
  ;({ rows } = await arranging(page))
  await expect(rows.nth(1)).toHaveText('Fluxos em andamento')
})

test.describe('under a finger', () => {
  test.use(FINGER)

  test('a card held still is dragged to another place', async ({ page }) => {
    await home(page, 'days')
    const { rows } = await arranging(page)
    const from = (await rows.nth(0).boundingBox())!
    const to = (await rows.nth(1).boundingBox())!
    const session = await page.context().newCDPSession(page)
    const at = (y: number) => [{ x: from.x + 80, y }]
    await session.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: at(from.y + from.height / 2) })
    await expect(rows.nth(0)).toHaveAttribute('data-held', '')
    for (const part of [0.3, 0.55, 0.8]) await session.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: at(to.y + to.height * part) })
    await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
    await expect(rows.nth(1)).toHaveText('Fluxos em andamento')
  })
})

// The demo keeps the talk of Nina in this scene; in the one of a day Tobias was never spoken to.
for (const [what, scene, bot, address] of [
  ['a conversation with it', 'inside', 'Nina', /#\/conversa\//],
  ['a new conversation, without one', 'day', 'Tobias', /#\/nova\/tobias$/],
] as const)
  test(`a file let go over a bot goes to the field of ${what}`, async ({ page }) => {
    const problems = problemsOf(page)
    await page.goto(`/?scene=${scene}#/conversas`)
    await dropOn(page, bot)
    await expect(page).toHaveURL(address)
    await expect(page.getByText('nota.txt')).toBeVisible()
    expect(problems).toEqual([])
  })

test('a page that takes long has its shape meanwhile, and nothing moves when it comes', async ({ page }) => {
  const release = await holdRoutines(page)
  await home(page)
  await page.evaluate(() => {
    const measured = window as unknown as { shifted: number }
    measured.shifted = 0
    new PerformanceObserver((list) => {
      for (const entry of list.getEntries()) measured.shifted += (entry as unknown as { value: number }).value
    }).observe({ type: 'layout-shift' })
  })
  await goTo(page, '#/rotinas')
  await expect(coming(page)).toBeVisible()
  release()
  await expect(coming(page)).toHaveCount(0)
  await expect(greeting(page)).toHaveText('Rotinas')
  expect(await page.evaluate(() => (window as unknown as { shifted: number }).shifted)).toBe(0)
})

test('a page that comes at once is never preceded by its shape', async ({ page }) => {
  await home(page)
  // Seen once, so that it is here already: how long it takes to arrive is of the machine.
  await goTo(page, '#/rotinas')
  await expect(greeting(page)).toHaveText('Rotinas')
  await goTo(page, '#/')
  await expect(greeting(page)).not.toHaveText('Rotinas')
  await page.evaluate(() => {
    const seen = window as unknown as { shapes: number }
    seen.shapes = 0
    new MutationObserver(() => (seen.shapes += document.querySelector('[data-coming]') ? 1 : 0)).observe(document.body, { childList: true, subtree: true })
  })
  await goTo(page, '#/rotinas')
  await expect(page.getByRole('heading', { level: 1, name: 'Rotinas' })).toBeVisible()
  expect(await page.evaluate(() => (window as unknown as { shapes: number }).shapes)).toBe(0)
})

test('with less movement asked for, the shape stands still', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await holdRoutines(page)
  await home(page)
  await goTo(page, '#/rotinas')
  await expect(coming(page)).toHaveCSS('animation-iteration-count', '1')
})

photographed('the keys', 'f490', async (page) => {
  await home(page)
  await keysOpen(page)
})

photographed('the card of the settings, with the screen and the sounds', 'f491', async (page) => {
  await page.goto('/?scene=still#/configuracoes/dispositivos')
  await card(page).scrollIntoViewIfNeeded()
})

photographed('arranging the home screen', 'f492', async (page) => {
  await home(page, 'days')
  await arranging(page)
})

photographed('the shape of a page that is coming', 'f494', async (page) => {
  await holdRoutines(page)
  await home(page)
  await goTo(page, '#/rotinas')
  await expect(coming(page)).toBeVisible()
})

photographed('a file dropped on a bot', 'f495', async (page) => {
  await page.goto('/?scene=inside#/conversas')
  await dropOn(page, 'Nina')
  // A phone keeps the files of a conversation in its menu, not beside the talk.
  if (page.viewportSize()!.width < 500) {
    await expect(page).toHaveURL(/#\/conversa\//)
    await page.getByRole('button', { name: 'Mais opções' }).click()
    await page.getByRole('button', { name: /^Anexos/ }).click()
  }
  await expect(page.getByText('nota.txt')).toBeVisible()
})
