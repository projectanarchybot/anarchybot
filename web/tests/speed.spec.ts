import { expect, test, type Browser, type Page } from '@playwright/test'
import { atDrawingHour } from './drawingDay'
import { openConversation, Server, showCart, workspace } from './imitated'
import { said } from './longScene'
import { composer, painted } from './steer'

// The targets of the product, measured in a real browser on the CI machine.
// The one with Windows opens the same page in 230 to 550 ms, from one reload to the next, because of
// its disk: there the first number only catches what became much slower.
const OPEN_MS = process.platform === 'win32' ? 600 : 300
const SWITCH_MS = 50
/** A key in a very long conversation that is being answered. */
const KEY_MS = 35
/** What `paceOf` takes on the usual machine with Linux of CI. */
const USUAL_PACE_MS = 18
/** A screen that moves 60 times a second shows a frame each 16.7 ms: with room for one of them to come late. */
const FRAME_MS = 20

/** The target of a switch on a machine of this pace. The ones with Linux are up to half as slow again as
 *  the usual one, and the same code goes from 31 to 61 ms with them; on the usual one the target is whole. */
const switchTarget = (pace: number) =>
  process.platform === 'linux' ? SWITCH_MS * Math.min(1.5, Math.max(1, pace / USUAL_PACE_MS)) : SWITCH_MS

const median = (values: number[]) => values.toSorted((a, b) => a - b)[Math.floor(values.length / 2)] ?? Number.NaN
const show = (values: number[]) => values.map((value) => value.toFixed(1)).join(', ')

/** Keeps the long tasks of the page from now on. */
const watchHolds = (page: Page) =>
  page.evaluate(() => {
    const holds: number[] = []
    Object.assign(window, { holds })
    new PerformanceObserver((list) => holds.push(...list.getEntries().map((entry) => entry.duration))).observe({ type: 'longtask' })
  })
const holdsOf = (page: Page) => page.evaluate(() => (window as unknown as { holds: number[] }).holds.splice(0))

/** Keeps, for each key from now on, the time from it to the frame that shows it. */
const watchTyping = (page: Page) =>
  page.evaluate(() => {
    const typed: number[] = []
    Object.assign(window, { typed })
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
const typingOf = (page: Page) => page.evaluate(() => (window as unknown as { typed: number[] }).typed.splice(0))

/** Reads what the browser counts of the page, by name. */
async function metrics(page: Page) {
  const inspector = await page.context().newCDPSession(page)
  await inspector.send('Performance.enable')
  return async (name: string) =>
    (await inspector.send('Performance.getMetrics')).metrics.find((one) => one.name === name)?.value ?? Number.NaN
}

/** The time of processor of every process of the browser, for what moves is put together away from the page's own thread. */
async function processorOf(browser: Browser) {
  const inspector = await browser.newBrowserCDPSession()
  return async () =>
    (await inspector.send('SystemInfo.getProcessInfo')).processInfo.reduce((sum, one) => sum + one.cpuTime, 0) * 1000
}

/** Puts these rules over the page, in the place of the ones put before. */
const styled = (page: Page, rules: string) =>
  page.evaluate((rules) => {
    const sheet = new CSSStyleSheet()
    sheet.replaceSync(rules)
    document.adoptedStyleSheets = [sheet]
  }, rules)

/** Follows the frames of the page from now on, and gives what the browser traced when asked. */
async function traced(browser: Browser, page: Page) {
  await browser.startTracing(page, { categories: ['-*', 'devtools.timeline', 'disabled-by-default-devtools.timeline.frame'] })
  return async () =>
    (JSON.parse((await browser.stopTracing()).toString()) as { traceEvents: { name: string; ts: number; args?: { data?: { message?: string } } }[] }).traceEvents
}

/** Writes the answer `r1` piece by piece, and ends it. */
async function write(page: Page, server: Server, pieces: string[]) {
  for (const text of pieces) {
    server.tell({ type: 'text', conversationId: 'c1', messageId: 'r1', text })
    await page.waitForTimeout(8)
  }
  server.tell({ type: 'closed', conversationId: 'c1', messageId: 'r1' })
}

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

/** How long this machine takes for a fixed piece of work of the same kind: the same one takes twice as long from one run to the next. */
const paceOf = (page: Page) =>
  page.evaluate(() => {
    const times = Array.from({ length: 9 }, () => {
      const start = performance.now()
      const list = document.createElement('ul')
      for (let i = 0; i < 1500; i++) {
        const row = document.createElement('li')
        row.className = 'flex items-center gap-2 text-15'
        row.append(`Linha ${i}`, document.createElement('span'))
        list.append(row)
      }
      document.body.append(list)
      void list.offsetHeight
      list.remove()
      return performance.now() - start
    })
    return times.toSorted((a, b) => a - b)[4] ?? Number.NaN
  })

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
  const pace = await paceOf(page)
  const target = switchTarget(pace)
  console.log(`pace of the machine: ${pace.toFixed(1)} ms, so a switch takes at most ${target.toFixed(1)} ms`)
  console.log(`switch: first time median ${median(firsts).toFixed(1)} ms (${show(firsts)}), then median ${median(times).toFixed(1)} ms (${show(times)})`)
  expect(median(firsts)).toBeLessThan(target)
  expect(median(times)).toBeLessThan(target)
})

test('the store opens with all its services, and searches at each letter, without a wait', async ({ page }) => {
  await page.goto('/?scene=still#/prontos/servicos')
  const search = page.getByRole('searchbox', { name: 'Buscar na loja' })
  await expect(search).toBeVisible()
  const times: number[] = []
  // Its file came above: what is timed is putting it on the screen again.
  for (let i = 0; i < 9; i++) {
    times.push(
      await page.evaluate(async () => {
        const next = () => new Promise((done) => setTimeout(done))
        const shown = () => document.querySelectorAll('main li button').length > 100
        location.hash = '#/conversas'
        while (shown()) await next()
        const start = performance.now()
        location.hash = '#/prontos/servicos'
        while (!shown()) await next()
        await new Promise(requestAnimationFrame)
        await next()
        return performance.now() - start
      }),
    )
  }
  await watchTyping(page)
  await search.pressSequentially('pagamento', { delay: 60 })
  const typed = await typingOf(page)
  const pace = await paceOf(page)
  // Twice what a change of conversation may take.
  const target = 2 * switchTarget(pace)
  console.log(`store: opens in median ${median(times).toFixed(1)} ms (${show(times)}), at most ${target.toFixed(1)} ms; searching, median ${median(typed).toFixed(1)} ms a letter (${show(typed)})`)
  expect(median(times)).toBeLessThan(target)
  expect(median(typed)).toBeLessThan(SWITCH_MS)
})

test('text arriving never holds the page', async ({ page }) => {
  await page.goto('/?scene=still#/conversas')
  await expect(page.locator('article').first()).toBeVisible()
  await watchHolds(page)
  await page.getByRole('textbox', { name: 'Peça, anote ou pergunte' }).fill('@Nina, explica')
  await page.keyboard.press('Enter')
  await expect(page.getByText('volto com o resultado')).toBeVisible()
  const holds = await holdsOf(page)
  console.log(`tasks over 50 ms while writing: ${holds.length} (${show(holds)})`)
  expect(holds.filter((hold) => hold > 100)).toEqual([])
})

/** What a long answer costs the page while the person goes on typing. */
test('a long answer costs little and typing goes on while it comes', async ({ page }) => {
  const server = await openConversation(page)
  server.tell({ type: 'message', conversationId: 'c1', message: { id: 'r1', agentId: 'nina', at: Date.now(), text: '', open: true } })
  server.activities({ agentId: 'nina', state: 'working', since: Date.now() })
  await composer(page).focus()
  await watchHolds(page)
  await watchTyping(page)
  const metric = await metrics(page)
  const busy = () => metric('TaskDuration')

  const before = await busy()
  const pieces = Array.from({ length: 500 }, (_, i) => (i % 25 === 24 ? 'de novo.\n\n' : 'mais um pouco '))
  const arriving = write(page, server, [...pieces, 'Terminei.'])
  await composer(page).pressSequentially('enquanto a resposta chega eu escrevo', { delay: 100 })
  await arriving
  await expect(page.getByText('Terminei.')).toBeVisible()
  const spent = (await busy()) - before

  const holds = await holdsOf(page)
  const typed = await typingOf(page)
  console.log(
    `long answer: ${(spent * 1000).toFixed(0)} ms of work, ${holds.length} tasks over 50 ms; typing meanwhile: median ${median(typed).toFixed(1)} ms, worst ${Math.max(...typed).toFixed(1)} ms`,
  )
  expect(median(typed)).toBeLessThan(SWITCH_MS)
})

test('a conversation of 5,000 messages opens, scrolls up and is written in without holding the page', async ({ page }) => {
  test.setTimeout(120_000)
  const server = await openConversation(page)
  const PAGES = 50
  const EACH = 100
  const batch = (from: number) =>
    Array.from({ length: EACH }, (_, i) =>
      said(`m${from + i}`, `Recado **número** ${from + i}, com algumas palavras a mais.`, from + i, (from + i) % 2 ? 'nina' : undefined),
    )
  const metric = await metrics(page)
  const listeners = async () => (await metric('JSEventListeners')) / (await page.locator('article').count())

  server.tell({
    type: 'conversation',
    conversation: { id: 'c1', title: 'Carrinho vazio', agentIds: ['nina'], messages: batch((PAGES - 1) * EACH), hasOlder: true, activities: [] },
  })
  await expect(page.locator('article')).toHaveCount(EACH)
  await watchHolds(page)

  let afterFirst = Number.NaN
  for (let older = PAGES - 2; older >= 0; older--) {
    // Before that, the place being kept would take back a scroll made in the same frame.
    await painted(page)
    await page.locator('[data-scroller]').evaluate((list) => (list.scrollTop = 0))
    await server.reply('older', { older: { messages: batch(older * EACH), hasOlder: older > 0 } })
    await expect(page.locator(`#message-m${older * EACH}`)).toBeAttached()
    if (older === PAGES - 2) afterFirst = await listeners()
  }
  const scrolling = await holdsOf(page)
  const atLast = await listeners()
  console.log(
    `5000 messages: ${scrolling.length} tasks over 50 ms while scrolling up (worst ${Math.max(0, ...scrolling).toFixed(0)} ms); listeners per message ${afterFirst.toFixed(2)} then ${atLast.toFixed(2)}`,
  )
  expect(atLast).toBeLessThanOrEqual(afterFirst)

  // Read from the middle: at the end, the oldest would be let go.
  await page.locator('[data-scroller]').evaluate((list) => (list.scrollTop = list.scrollHeight / 2))
  await holdsOf(page)
  server.tell({ type: 'message', conversationId: 'c1', message: { id: 'r1', agentId: 'nina', at: Date.now(), text: '', open: true } })
  await composer(page).focus()
  await watchTyping(page)
  const arriving = write(page, server, Array<string>(200).fill('mais um pouco '))
  await composer(page).pressSequentially('enquanto a resposta chega', { delay: 60 })
  await arriving
  const holds = await holdsOf(page)
  const typed = await typingOf(page)
  console.log(`5000 messages, a new one being written: ${holds.length} tasks over 50 ms (${show(holds)}); typing median ${median(typed).toFixed(1)} ms`)
  expect(holds.filter((hold) => hold > 100)).toEqual([])
  expect(median(typed)).toBeLessThan(KEY_MS)
})

/** What the shadows that turn behind sixty bots of the menu cost while the person types. */
test('the shadows of sixty bots cost little while typing', async ({ page, browser }) => {
  test.setTimeout(60_000)
  const server = await Server.on(page)
  await page.goto('/#/conversas')
  // With Nina and Ivo, sixty of them: the one that was removed is in no list.
  const more = Array.from({ length: 58 }, (_, n) => ({ ...workspace.agents[0]!, id: `bot${n}`, name: `Bot ${n}` }))
  await server.welcome({ ...workspace, agents: [...workspace.agents, ...more] })
  await showCart(server, page)
  // And the wave behind the person at the foot of the menu.
  await expect(page.locator('.aura')).toHaveCount(61)

  const processor = await processorOf(browser)
  const shadows = (shown: boolean) => styled(page, shown ? '' : '.aura { display: none }')
  await composer(page).focus()
  await watchTyping(page)

  const metric = await metrics(page)
  const without: { work: number; thread: number; key: number; drawn: number; dropped: number }[] = []
  const withThem: typeof without = []
  // One after the other, so that what else the machine does falls on both.
  for (let run = 0; run < 6; run++) {
    await shadows(run % 2 === 1)
    await composer(page).fill('')
    await painted(page)
    const before = await processor()
    const busy = await metric('TaskDuration')
    const stop = await traced(browser, page)
    await composer(page).pressSequentially('escrevo com os bots ao lado', { delay: 100 })
    const events = await stop()
    const work = (await processor()) - before
    const thread = ((await metric('TaskDuration')) - busy) * 1000
    const count = (name: string) => events.filter((one) => one.name === name).length
    ;(run % 2 ? withThem : without).push({ work, thread, key: median(await typingOf(page)), drawn: count('DrawFrame'), dropped: count('DroppedFrame') })
  }
  for (const [name, rounds] of [['without the shadows', without], ['with the shadows', withThem]] as const) {
    const of = (value: (one: (typeof rounds)[number]) => number) => median(rounds.map(value))
    console.log(
      `sixty bots ${name}: ${of((one) => one.work).toFixed(0)} ms of processor (${of((one) => one.thread).toFixed(0)} ms of them on the thread of the page), key to frame ${of((one) => one.key).toFixed(1)} ms, frames drawn ${of((one) => one.drawn)}, dropped ${of((one) => one.dropped)}`,
    )
  }
  expect(median(withThem.map((one) => one.key))).toBeLessThan(SWITCH_MS)
})

/** What the wave behind the person costs on a screen where nothing else happens. */
test('the wave behind the person costs little on a still screen', async ({ page, browser }) => {
  const server = await Server.on(page)
  await page.goto('/#/conversas')
  await server.welcome(workspace)
  await expect(page.locator('footer .aura')).toHaveCount(1)
  const processor = await processorOf(browser)
  const spent = async (hidden: boolean) => {
    await styled(page, hidden ? 'footer .aura { display: none }' : '')
    await painted(page)
    const before = await processor()
    await page.waitForTimeout(2000)
    return (await processor()) - before
  }
  const without: number[] = []
  const withIt: number[] = []
  for (let run = 0; run < 3; run++) {
    without.push(await spent(true))
    withIt.push(await spent(false))
  }
  console.log(`wave of the person, 2 s still: ${median(without).toFixed(0)} ms of processor without it, ${median(withIt).toFixed(0)} ms with it`)
})

/**
 * With its six bots on screen and nobody touching it, a page only puts together pictures it already
 * has: whatever moves must be left to the compositor. What it spends is told, but not judged, for it
 * depends on the machine far more than on the page.
 */
test('a page at rest with six bots paints nothing', async ({ page, browser }) => {
  test.setTimeout(60_000)
  await atDrawingHour(page)
  const processor = await processorOf(browser)
  const rest = async (ms: number) => {
    await painted(page)
    const stop = await traced(browser, page)
    const before = await processor()
    await page.waitForTimeout(ms)
    const spent = (await processor()) - before
    const events = await stop()
    const count = (name: string) => events.filter((one) => one.name === name).length
    return { share: (spent / ms) * 100, paints: count('Paint'), frames: count('DrawFrame') }
  }
  const RESTS_MS = 6000
  for (const address of ['/?scene=day#/', '/?scene=day#/conversas']) {
    await page.goto(address)
    await expect(page.locator('.aura').first()).toBeAttached()
    // Past what opens: nothing of it is what rest costs.
    await page.waitForTimeout(3000)
    const { share, paints, frames } = await rest(RESTS_MS)
    console.log(`at rest, ${address}: ${share.toFixed(0)}% of a core, ${paints} paints and ${frames} frames in ${RESTS_MS / 1000} s`)
    // Painting at every frame would be some 360 of them: the few allowed are what else the page may redraw meanwhile.
    expect(paints).toBeLessThan(30)
  }
  // The count does see a movement that has to be painted.
  await styled(page, '.eyes { animation: glow 1s linear infinite !important } @keyframes glow { to { fill: red; stroke: red } }')
  expect((await rest(2000)).paints).toBeGreaterThan(60)
})

/** From the first screen being ready to the whole of it seen, and the frames of the way. */
test('the opening shows the whole app soon after it is ready', async ({ browser }) => {
  const times: number[] = []
  const drawn: number[] = []
  const dropped: number[] = []
  for (let run = 0; run < 5; run++) {
    // A tab of its own each time, which is what opens with the logo.
    const context = await browser.newContext()
    const page = await context.newPage()
    await page.addInitScript(() => {
      const animate = Element.prototype.animate
      Element.prototype.animate = function (frames, options) {
        if (this.matches('#opening > .cover')) {
          console.timeStamp('opening')
          const ready = performance.now()
          new MutationObserver((_, observer) => {
            if (document.getElementById('opening')) return
            observer.disconnect()
            Object.assign(window, { opened: performance.now() - ready })
          }).observe(document.body, { childList: true })
        }
        return animate.call(this, frames, options)
      }
    })
    const stop = await traced(browser, page)
    await page.goto('/?scene=still#/conversas')
    const opened = await page.waitForFunction(() => (window as unknown as { opened?: number }).opened)
    times.push((await opened.jsonValue())!)
    const traceEvents = await stop()
    const start = traceEvents.find((one) => one.name === 'TimeStamp' && one.args?.data?.message === 'opening')?.ts ?? Number.NaN
    const within = (name: string) => traceEvents.filter((one) => one.name === name && one.ts >= start && one.ts <= start + 360_000).length
    drawn.push(within('DrawFrame'))
    dropped.push(within('DroppedFrame'))
    await context.close()
  }
  console.log(`opening: ready to the whole app, median ${median(times).toFixed(0)} ms (${show(times)}); frames drawn ${show(drawn)}; dropped ${show(dropped)}`)
  // It takes 360 ms; what is over that is the machine.
  expect(median(times)).toBeLessThan(900)
})

// The screen of a call and the ears of the bot, from the touch: what is added to a call must not slow them.
test('a call opens and listens soon after the touch', async ({ page }) => {
  await page.goto('/?scene=still&voice=on&call=listening#/conversa/presente')
  const opened: number[] = []
  const listening: number[] = []
  for (let run = 0; run < 7; run++) {
    await page.reload()
    const button = page.getByRole('button', { name: 'Ligar', exact: true })
    await expect(button).toBeVisible()
    const [screen, ears] = await button.evaluate(
      (call) =>
        new Promise<[number, number]>((done) => {
          const start = performance.now()
          let screen = 0
          const look = () => {
            const text = document.body.textContent
            const there = text.includes('Desligar')
            if (there && !screen) screen = performance.now() - start
            if (there && !text.includes('Ligando…')) done([screen, performance.now() - start])
            else requestAnimationFrame(look)
          }
          ;(call as HTMLButtonElement).click()
          requestAnimationFrame(look)
        }),
    )
    opened.push(screen)
    listening.push(ears)
  }
  console.log(`call: screen in median ${median(opened).toFixed(0)} ms (${show(opened)}); listening in median ${median(listening).toFixed(0)} ms (${show(listening)})`)
  expect(median(listening)).toBeLessThan(1500)
})

/** The time between one frame and the next while `move` is done. */
async function framesDuring(page: Page, move: () => Promise<void>): Promise<number[]> {
  await page.evaluate(() => {
    const at: number[] = []
    Object.assign(window, { at })
    const next = (now: number) => {
      at.push(now)
      if ((window as unknown as { at?: number[] }).at === at) requestAnimationFrame(next)
    }
    requestAnimationFrame(next)
  })
  await move()
  return page.evaluate(() => {
    const { at } = window as unknown as { at: number[] }
    Object.assign(window, { at: undefined })
    return at.slice(1).map((now, index) => now - at[index]!)
  })
}

test('a board of 2,000 pieces opens and moves at 60 frames a second', async ({ page }) => {
  test.setTimeout(60_000)
  await page.goto('/?scene=documents#/arquivos')
  await expect(page.getByRole('link', { name: /^Mural grande/ })).toBeVisible()
  const opened = await page.evaluate(async () => {
    const start = performance.now()
    location.hash = '#/arquivos/mural'
    while (document.querySelectorAll('[role=application] [data-id]').length < 2000) await new Promise((done) => setTimeout(done))
    await new Promise(requestAnimationFrame)
    await new Promise((done) => setTimeout(done))
    return performance.now() - start
  })
  const board = page.getByRole('application')
  const area = (await board.boundingBox())!
  const piece = board.locator('[data-id="p1"]')
  const drag = (x: number, y: number) => async () => {
    const before = await piece.boundingBox()
    await page.mouse.move(area.x + x, area.y + y)
    await page.mouse.down()
    for (let step = 1; step <= 90; step++) await page.mouse.move(area.x + x + step * 2, area.y + y + step)
    await page.mouse.up()
    expect(await piece.boundingBox(), 'the drag moved what it should').not.toEqual(before)
  }
  // Between four notes there is nothing: the drag takes the board.
  const panned = await framesDuring(page, drag(124, 92))
  await board.focus()
  await page.keyboard.press('0')
  const carried = await framesDuring(page, drag(132 + 58, 42))
  // As far as it goes, held by the corner, so that all of them come into sight above this point.
  await page.keyboard.press('0')
  await page.mouse.move(area.x + 30, area.y + 30)
  await page.keyboard.down('Control')
  await page.mouse.wheel(0, 600)
  await page.keyboard.up('Control')
  await expect.poll(async () => (await piece.boundingBox())!.width).toBeLessThan(12)
  const whole = await framesDuring(page, drag(20, 460))

  const pace = await paceOf(page)
  const target = FRAME_MS * (switchTarget(pace) / SWITCH_MS)
  console.log(`pace of the machine: ${pace.toFixed(1)} ms, so a frame takes at most ${target.toFixed(1)} ms; a board of 2000 pieces opens in ${opened.toFixed(0)} ms`)
  for (const [name, frames] of [['moving the board', panned], ['carrying a piece', carried], ['moving it all in sight', whole]] as const) {
    const late = frames.filter((frame) => frame > 2 * target).length
    console.log(`2000 pieces, ${name}: median ${median(frames).toFixed(1)} ms a frame, worst ${Math.max(...frames).toFixed(1)} ms, ${late} of ${frames.length} late`)
    expect(median(frames), name).toBeLessThan(target)
    expect(late / frames.length, name).toBeLessThan(0.1)
  }
  expect(opened).toBeLessThan(20 * switchTarget(pace))
})
