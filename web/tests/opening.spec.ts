import { expect, test, type Page } from '@playwright/test'

/** The conversations of the demo, where nothing happens by itself. */
const CHATS = '/?scene=still#/conversas'
const WINDOW = { light: 'rgb(233, 235, 239)', dark: 'rgb(8, 9, 10)' }
const phone = { width: 390, height: 844 }

const opening = (page: Page) => page.locator('#opening')
const ring = (page: Page) => opening(page).locator('.ring')
const balls = (page: Page) => opening(page).locator('.ball')
const heading = (page: Page, name: string) => page.getByRole('heading', { level: 1, name })

/** Keeps the scripts of the app from arriving until the returned function is called. */
async function holdScripts(page: Page): Promise<() => void> {
  let release = () => {}
  const released = new Promise<void>((done) => (release = done))
  await page.route('**/assets/*.js', async (route) => {
    await released
    await route.continue()
  })
  return release
}

/** How fast every animation of the page goes from now on: 0 stops them all. */
async function pace(page: Page, rate: number) {
  const session = await page.context().newCDPSession(page)
  await session.send('Animation.enable')
  await session.send('Animation.setPlaybackRate', { playbackRate: rate })
}

/** The page as it is before any script of the app. */
async function beforeTheApp(page: Page): Promise<() => void> {
  const release = await holdScripts(page)
  await page.goto(CHATS, { waitUntil: 'commit' })
  await expect(balls(page)).toHaveCount(5)
  await expect(ring(page)).toBeVisible()
  return release
}

async function middle(of: ReturnType<Page['locator']>) {
  const box = (await of.boundingBox())!
  return { x: box.x + box.width / 2, y: box.y + box.height / 2, width: box.width }
}

/** The middle of each ball: one that is growing still has it in the same place. */
const centers = (page: Page) =>
  balls(page).evaluateAll((all) =>
    all.map((ball) => {
      const { left, top, width, height } = ball.getBoundingClientRect()
      return { x: left + width / 2, y: top + height / 2 }
    }),
  )

for (const [name, system, chosen, window] of [
  ['of a light system', 'light', undefined, WINDOW.light],
  ['of a dark system', 'dark', undefined, WINDOW.dark],
  ['chosen dark', 'light', 'dark', WINDOW.dark],
  ['chosen light', 'dark', 'light', WINDOW.light],
] as const) {
  test(`the logo is there before any script of the app, in the theme ${name}`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: system })
    if (chosen) await page.addInitScript((theme) => localStorage.setItem('theme', theme), chosen)
    await beforeTheApp(page)
    await expect(opening(page).locator('.cover')).toHaveCSS('background-color', window)
    await expect(page.locator('#app')).toBeEmpty()
  })
}

test('the logo is in the middle, larger on a wide screen', async ({ page }) => {
  await beforeTheApp(page)
  // The box of the logo is 160 wide there and 128 on a narrow one, the empty ring at its top.
  const wide = await middle(ring(page))
  expect(wide.x).toBeCloseTo(720, 0)
  expect(wide.y).toBeCloseTo(450 - 80 + (17.2 * 160) / 88, 0)
  expect(wide.width).toBeCloseTo((27 * 160) / 88, 0)
  await page.setViewportSize(phone)
  const narrow = await middle(ring(page))
  expect(narrow.x).toBeCloseTo(195, 0)
  expect(narrow.y).toBeCloseTo(422 - 64 + (17.2 * 128) / 88, 0)
  expect(narrow.width).toBeCloseTo((27 * 128) / 88, 0)
})

test('nothing moves before 400 ms, and then the balls grow one by one, 14% at most', async ({ page }) => {
  await beforeTheApp(page)
  const sizes = (at: number) =>
    page.evaluate((at) => {
      for (const one of document.getAnimations()) {
        one.pause()
        one.currentTime = at
      }
      return [...document.querySelectorAll('#opening > .ball')].map((ball) => new DOMMatrixReadOnly(getComputedStyle(ball).transform).a)
    }, at)
  expect(await sizes(0)).toEqual([1, 1, 1, 1, 1])
  expect(await sizes(399)).toEqual([1, 1, 1, 1, 1])
  // The one at the left, which is the third drawn, is the first to grow.
  const first = await sizes(580)
  expect(first[2]).toBeCloseTo(1.14, 2)
  expect([first[3], first[1], first[4]]).toEqual([1, 1, 1])
  for (let at = 400; at <= 1400; at += 50) {
    for (const size of await sizes(at)) {
      expect(size).toBeGreaterThanOrEqual(1)
      expect(size).toBeLessThanOrEqual(1.1401)
    }
  }
})

test('a touch and a key during the opening reach the app under it', async ({ page }) => {
  const release = await beforeTheApp(page)
  // Slow enough to be still going at the end of the test.
  await pace(page, 0.02)
  release()
  await expect(heading(page, 'Pix cobrado em dobro')).toBeVisible()
  await page.getByRole('navigation', { name: 'Conversas' }).getByRole('link', { name: /Tela de agenda no celular/ }).click()
  await expect(heading(page, 'Tela de agenda no celular')).toBeVisible()
  await page.keyboard.press('Control+k')
  await expect(page.getByRole('dialog')).toBeVisible()
  await expect(opening(page)).toHaveCount(1)
})

test('a page loaded again in the same tab just appears', async ({ page }) => {
  await page.goto(CHATS)
  await expect(opening(page)).toHaveCount(0)
  const release = await holdScripts(page)
  await page.reload({ waitUntil: 'commit' })
  await expect(opening(page)).toHaveCount(1)
  await expect(opening(page)).toBeHidden()
  release()
  await expect(opening(page)).toHaveCount(0)
})

test('with less motion asked for, the logo only fades into the app', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' })
  const release = await beforeTheApp(page)
  expect(await page.evaluate(() => document.getAnimations().length)).toBe(0)
  await pace(page, 0)
  release()
  const moving = () =>
    page.evaluate(() =>
      (document.querySelector('#opening')?.getAnimations({ subtree: true }) ?? []).map(({ effect }) => ({
        changes: (effect as KeyframeEffect)
          .getKeyframes()
          .flatMap((frame) => Object.keys(frame).filter((key) => !['offset', 'computedOffset', 'easing', 'composite'].includes(key))),
        lasts: effect!.getTiming().duration,
      })),
    )
  await expect.poll(moving).toEqual([{ changes: ['opacity'], lasts: 150 }])
  await pace(page, 1)
  await expect(opening(page)).toHaveCount(0)
})

for (const [prefix, size] of [
  ['', undefined],
  ['celular-', phone],
] as const) {
  for (const theme of ['light', 'dark'] as const) {
    test(`${prefix}the ring grows out of the logo with the app inside it, ${theme}`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: theme })
      if (size) await page.setViewportSize(size)
      const release = await beforeTheApp(page)
      await pace(page, 0)
      const center = await middle(ring(page))
      const spots = await centers(page)
      release()
      const chats = page.getByRole('navigation', { name: 'Conversas' })
      await expect(chats).toBeVisible()
      await expect.poll(() => page.evaluate(() => document.querySelector('#opening > .cover')?.getAnimations().length)).toBe(1)
      const inside = await chats.boundingBox()
      for (const at of [0, 60, 120, 180]) {
        await page.evaluate((at) => {
          for (const one of document.querySelector('#opening')!.getAnimations({ subtree: true })) {
            one.pause()
            one.currentTime = at
          }
        }, at)
        // Each ball leaves from its own place in the logo, away from the ring.
        const now = await centers(page)
        spots.forEach((spot, index) => {
          const gone = Math.hypot(now[index]!.x - center.x, now[index]!.y - center.y)
          const was = Math.hypot(spot.x - center.x, spot.y - center.y)
          if (at === 0) expect(Math.hypot(now[index]!.x - spot.x, now[index]!.y - spot.y)).toBeLessThan(1)
          else expect(gone).toBeGreaterThan(was)
        })
        await page.screenshot({ path: `shots/${prefix}abertura-${theme}-${at}.png` })
      }
      await pace(page, 1)
      await page.evaluate(() => document.querySelector('#opening')!.getAnimations({ subtree: true }).forEach((one) => one.play()))
      await expect(opening(page)).toHaveCount(0)
      // It was already at its size and place.
      expect(await chats.boundingBox()).toEqual(inside)
    })
  }
}

for (const [name, size, side] of [
  ['a wide', { width: 1440, height: 900 }, 160],
  ['a narrow', phone, 128],
] as const) {
  test(`with no server, the screen that says so keeps the logo where the opening had it, on ${name} screen`, async ({ page }) => {
    await page.setViewportSize(size)
    await page.route('**/session', (route) => route.abort())
    await page.routeWebSocket('/live', (socket) => void socket.close())
    await page.goto('/')
    await expect(heading(page, 'Não foi possível falar com o programa')).toBeVisible()
    await expect(opening(page)).toHaveCount(0)
    const logo = await middle(page.getByRole('main').locator('svg').first())
    expect(logo.width).toBeCloseTo(side, 0)
    expect(logo.x).toBeCloseTo(size.width / 2, 0)
    expect(logo.y).toBeCloseTo(size.height / 2, 0)
  })
}
