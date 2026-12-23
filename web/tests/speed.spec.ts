import { expect, test, type Page } from '@playwright/test'
import { openConversation } from './imitated'
import { composer } from './steer'

// The targets of the product, measured in a real browser on the CI machine.
// The one with Windows opens the same page in 230 to 550 ms, from one reload to the next, because of
// its disk: there the first number only catches what became much slower.
const OPEN_MS = process.platform === 'win32' ? 600 : 300
const SWITCH_MS = 50

const median = (values: number[]) => values.toSorted((a, b) => a - b)[Math.floor(values.length / 2)] ?? Number.NaN
const show = (values: number[]) => values.map((value) => value.toFixed(1)).join(', ')

test('opens fast with everything cached', async ({ page }) => {
  await page.goto('/?scene=still#/conversas')
  const times: number[] = []
  for (let i = 0; i < 7; i++) {
    await page.reload()
    times.push(
      await page.evaluate(async () => {
        await document.fonts.ready
        while (performance.getEntriesByName('first-contentful-paint').length === 0) await new Promise(requestAnimationFrame)
        return performance.getEntriesByName('first-contentful-paint')[0]?.startTime ?? Number.NaN
      }),
    )
  }
  console.log(`open, cached: median ${median(times).toFixed(0)} ms (${show(times)})`)
  expect(median(times)).toBeLessThan(OPEN_MS)
})

/** From the click to the new conversation painted. */
const switchTo = (page: Page, title: string) =>
  page.evaluate(async (title) => {
    const link = [...document.querySelectorAll('nav a')].find((one) => one.textContent?.includes(title)) as HTMLElement | undefined
    if (!link || document.querySelector('h1')?.textContent === title) throw new Error(`cannot switch to ${title}`)
    const start = performance.now()
    link.click()
    while (document.querySelector('h1')?.textContent !== title) await new Promise((done) => setTimeout(done))
    await new Promise(requestAnimationFrame)
    await new Promise<void>((done) => {
      const { port1, port2 } = new MessageChannel()
      port1.onmessage = () => done()
      port2.postMessage(null)
    })
    return performance.now() - start
  }, title)

test('changes conversation without a wait', async ({ page }) => {
  await page.goto('/?scene=still#/conversas')
  await expect(page.locator('article').first()).toBeVisible()
  const firsts: number[] = []
  // One of these may take three times another on the same machine: a few say nothing.
  for (let i = 0; i < 15; i++) {
    // Leaves and comes back: a reload would return straight to the conversation being measured.
    await page.goto('about:blank')
    await page.goto('/?scene=still#/conversas')
    await expect(page.getByRole('heading', { level: 1, name: 'Pix cobrado em dobro' })).toBeVisible()
    firsts.push(await switchTo(page, 'Tela de agenda no celular'))
  }
  const times: number[] = []
  for (let i = 0; i < 8; i++) {
    times.push(await switchTo(page, i % 2 ? 'Tela de agenda no celular' : 'Pix cobrado em dobro'))
  }
  console.log(`switch: first time median ${median(firsts).toFixed(1)} ms (${show(firsts)}), then median ${median(times).toFixed(1)} ms (${show(times)})`)
  expect(median(firsts)).toBeLessThan(SWITCH_MS)
  expect(median(times)).toBeLessThan(SWITCH_MS)
})

test('text arriving never holds the page', async ({ page }) => {
  await page.goto('/?scene=still#/conversas')
  await expect(page.locator('article').first()).toBeVisible()
  await page.evaluate(() => {
    const holds: number[] = []
    Object.assign(window, { holds })
    new PerformanceObserver((list) => holds.push(...list.getEntries().map((entry) => entry.duration))).observe({ type: 'longtask' })
  })
  await page.getByRole('textbox', { name: 'Peça, anote ou pergunte' }).fill('@Nina, explica')
  await page.keyboard.press('Enter')
  await expect(page.getByText('volto com o resultado')).toBeVisible()
  const holds = await page.evaluate(() => (window as unknown as { holds: number[] }).holds)
  console.log(`tasks over 50 ms while writing: ${holds.length} (${show(holds)})`)
  expect(holds.filter((hold) => hold > 100)).toEqual([])
})

/** What a long answer costs the page while the person goes on typing. */
for (const [name, css] of Object.entries({
  asIs: '',
  noFade: '.fresh.fresh.fresh { animation: none !important }',
  steppedFade: '.fresh.fresh.fresh { animation-timing-function: steps(3) !important }',
  stillFaces: '.eyes.eyes.eyes { animation: none !important }',
  neither: '@media all { .fresh.fresh.fresh, .eyes.eyes.eyes { animation: none !important } }',
}))
test(`a long answer: ${name}`, async ({ page }) => {
  const server = await openConversation(page)
  // The policy of the page takes no style written into it.
  await page.evaluate((rule) => rule && document.styleSheets[0]?.insertRule(rule), css)
  server.tell({ type: 'message', conversationId: 'c1', message: { id: 'r1', agentId: 'nina', at: Date.now(), text: '', open: true } })
  server.activities({ agentId: 'nina', state: 'working', since: Date.now() })
  await composer(page).focus()
  await page.evaluate(() => {
    const holds: number[] = []
    const typed: number[] = []
    Object.assign(window, { holds, typed })
    new PerformanceObserver((list) => holds.push(...list.getEntries().map((entry) => entry.duration))).observe({ type: 'longtask' })
    // From the key to the frame that shows it.
    addEventListener(
      'keydown',
      () => {
        const start = performance.now()
        requestAnimationFrame(() => {
          const { port1, port2 } = new MessageChannel()
          port1.onmessage = () => typed.push(performance.now() - start)
          port2.postMessage(null)
        })
      },
      true,
    )
  })
  const inspector = await page.context().newCDPSession(page)
  await inspector.send('Performance.enable')
  const busy = async () =>
    (await inspector.send('Performance.getMetrics')).metrics.find((one) => one.name === 'TaskDuration')?.value ?? Number.NaN

  const before = await busy()
  const pieces = 500
  const arriving = (async () => {
    for (let i = 0; i < pieces; i++) {
      server.tell({ type: 'text', conversationId: 'c1', messageId: 'r1', text: i % 25 === 24 ? 'de novo.\n\n' : 'mais um pouco ' })
      await page.waitForTimeout(8)
    }
    server.tell({ type: 'text', conversationId: 'c1', messageId: 'r1', text: 'Terminei.' })
    server.tell({ type: 'closed', conversationId: 'c1', messageId: 'r1' })
  })()
  await composer(page).pressSequentially('enquanto a resposta chega eu escrevo', { delay: 100 })
  await arriving
  await expect(page.getByText('Terminei.')).toBeVisible()
  const spent = (await busy()) - before

  const { holds, typed } = await page.evaluate(() => {
    const measured = window as unknown as { holds: number[]; typed: number[] }
    return { holds: measured.holds, typed: measured.typed }
  })
  console.log(
    `long answer: ${(spent * 1000).toFixed(0)} ms of work, ${holds.length} tasks over 50 ms; typing meanwhile: median ${median(typed).toFixed(1)} ms, worst ${Math.max(...typed).toFixed(1)} ms`,
  )
  expect(median(typed)).toBeLessThan(SWITCH_MS)
})
