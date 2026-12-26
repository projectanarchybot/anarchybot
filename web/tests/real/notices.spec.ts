import { cp, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { expect, type Page } from '@playwright/test'
import { begin, createAgent, RealServer, test, enter } from './server'

/** The part of the service worker that is used here: the types of a page do not know the rest. */
type Scope = { registration: ServiceWorkerRegistration; dispatchEvent: (event: Event) => boolean }
declare const NotificationEvent: new (type: string, init: { notification: Notification }) => Event

/** Waits until the service worker is the one answering for the page. */
const controlled = (page: Page) => page.waitForFunction(() => navigator.serviceWorker.controller !== null)

const keptFiles = (page: Page) =>
  page.evaluate(async () => (await (await caches.open('program')).keys()).map((request) => new URL(request.url).pathname))

test('a new version of the program is shown at the next opening, and only program files are kept', async ({ page }) => {
  // A screen of its own, to be changed under the server.
  const web = await mkdtemp(join(tmpdir(), 'anarchy-web-'))
  await cp(resolve('dist'), web, { recursive: true })
  const server = await RealServer.start(web)
  try {
    await enter(page, server)
    await controlled(page)
    await page.reload()
    await expect.poll(() => keptFiles(page)).not.toHaveLength(0)
    for (const file of await keptFiles(page)) expect(file).toMatch(/^\/assets\//)

    const index = join(web, 'index.html')
    await writeFile(index, (await readFile(index, 'utf8')).replace('<title>anarchy</title>', '<title>anarchy</title><meta name="version" content="2">'))
    await rm(`${index}.br`)
    await page.reload()
    await expect(page.locator('meta[name="version"]')).toHaveCount(1)

    // A new service worker forgets what is no longer of the program.
    await page.evaluate(async () => (await caches.open('program')).put('/assets/old-1a2b.js', new Response('')))
    const worker = join(web, 'sw.js')
    await writeFile(worker, `${await readFile(worker, 'utf8')}\n// another version\n`)
    await rm(`${worker}.br`)
    await page.evaluate(async () => (await navigator.serviceWorker.ready).update())
    await expect.poll(() => keptFiles(page)).not.toContain('/assets/old-1a2b.js')
  } finally {
    await server.remove()
    await rm(web, { recursive: true, force: true })
  }
})

test('a pushed message becomes a notice, and clicking it opens its conversation', async ({ page, context, server }) => {
  await context.grantPermissions(['notifications'])
  const session = await context.newCDPSession(page)
  let registrationId = ''
  session.on('ServiceWorker.workerRegistrationUpdated', ({ registrations }) => (registrationId = registrations[0]?.registrationId ?? registrationId))
  await session.send('ServiceWorker.enable')
  await enter(page, server)
  await createAgent(page, 'Nina')
  await begin(page, 'echo oi')
  await expect(page).toHaveURL(/#\/conversa\//)
  const hash = new URL(page.url()).hash
  await page.evaluate(() => (location.hash = '#/agentes'))
  await controlled(page)
  await expect.poll(() => registrationId).not.toBe('')

  const origin = new URL(page.url()).origin
  const data = JSON.stringify({ title: 'Nina', body: 'Respondeu', tag: 'one', url: hash })
  // The browser may drop a message that comes while it is still starting the worker, and says nothing of it.
  await expect(async () => {
    await session.send('ServiceWorker.deliverPushMessage', { origin, registrationId, data })
    const [worker] = context.serviceWorkers()
    const shown = await worker?.evaluate(async () =>
      (await (self as unknown as Scope).registration.getNotifications()).map((one) => one.title),
    )
    expect(shown).toEqual(['Nina'])
  }).toPass({ intervals: [500] })

  const [worker] = context.serviceWorkers()
  if (!worker) throw new Error('no service worker')
  const titles = () =>
    worker.evaluate(async () => (await (self as unknown as Scope).registration.getNotifications()).map((one) => one.title))
  const push = (told: object) => session.send('ServiceWorker.deliverPushMessage', { origin, registrationId, data: JSON.stringify(told) })
  await push({ title: 'Tobias', body: 'Espera', tag: 'two', url: '#/' })
  await expect.poll(titles).toContain('Tobias')
  // What was answered comes with its tag to be taken down, and leaves nothing of its own.
  await push({ title: 'anarchy', body: 'Nada mais espera você.', tag: 'two', url: '#/', quiet: true, close: ['two'] })
  await expect.poll(titles).toEqual(['Nina'])

  await worker.evaluate(async () => {
    const scope = self as unknown as Scope
    const [notification] = await scope.registration.getNotifications()
    // A made-up click cannot be waited for, so only that part of it is left out.
    const click = new NotificationEvent('notificationclick', { notification: notification as Notification })
    Object.defineProperty(click, 'waitUntil', { value: () => {} })
    scope.dispatchEvent(click)
  })
  await expect(page).toHaveURL(new RegExp(`${hash}$`))
})
