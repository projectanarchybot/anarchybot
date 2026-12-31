// The service worker: it keeps the files of the program, shows the notices and takes what is shared to the program. No
// page, conversation or file of the team is kept here, so a new version of the program is seen the next time the page is
// opened.

// The build lists here the files of the program. Their names carry a hash of their content, so a kept one is never old.
const ASSETS = /*assets*/ []
const CACHE = 'program'
// What was shared waits here until the person says what to do with it. Read by `src/share/shared.ts`.
const SHARED = 'shared'

self.addEventListener('install', (event) => {
  void self.skipWaiting()
  // Where the browser can, opening a page does not even wake this up.
  event.addRoutes?.({ condition: { requestMode: 'navigate', requestMethod: 'get' }, source: 'network' })?.catch(() => {})
})

self.addEventListener('activate', (event) => event.waitUntil(forgetOld()))

async function forgetOld() {
  const cache = await caches.open(CACHE)
  const old = (await cache.keys()).filter((request) => !ASSETS.includes(new URL(request.url).pathname))
  await Promise.all(old.map((request) => cache.delete(request)))
  await self.clients.claim()
}

self.addEventListener('fetch', (event) => {
  const { request } = event
  const url = new URL(request.url)
  if (url.origin !== location.origin) return
  if (request.method === 'GET' && ASSETS.includes(url.pathname)) event.respondWith(kept(request))
  // Another site can post here too: it is only shown, and goes nowhere until the person chooses.
  else if (request.method === 'POST' && url.pathname === '/share') event.respondWith(keepShared(request))
})

async function keepShared(request) {
  const form = await request.formData()
  await caches.delete(SHARED)
  const cache = await caches.open(SHARED)
  const files = form.getAll('file').filter((file) => typeof file !== 'string' && file.size > 0)
  for (const [at, file] of files.entries()) {
    const headers = { 'content-type': file.type, 'x-name': encodeURIComponent(file.name) }
    await cache.put(`/shared/${at}`, new Response(file, { headers }))
  }
  const text = ['title', 'text', 'url'].map((name) => form.get(name)).filter(Boolean)
  await cache.put('/shared/text', new Response(text.join('\n')))
  return Response.redirect('/#/compartilhar', 303)
}

async function kept(request) {
  const cache = await caches.open(CACHE)
  const found = await cache.match(request)
  if (found) return found
  const response = await fetch(request)
  if (response.ok) await cache.put(request, response.clone())
  return response
}

self.addEventListener('push', (event) => event.waitUntil(tell(event.data.json())))

// One of the same tag takes the place of the one before, and is told again unless it is quiet. What
// was answered is taken down: a push has to show something, so one that only takes down is shown
// without a sound and closed at once.
async function tell({ title, body, tag, url, quiet = false, close = [], waits = 0 }) {
  const options = { body, tag, renotify: !quiet, silent: close.includes(tag), icon: '/icon-192.png', data: { url, waits } }
  await self.registration.showNotification(title, options)
  for (const gone of close) for (const shown of await self.registration.getNotifications({ tag: gone })) shown.close()
  await countOnIcon()
}

// The icon of the installed app counts what the notices up say waits. An open page knows more, and counts by itself.
async function countOnIcon() {
  const pages = await self.clients.matchAll({ type: 'window' })
  if (pages.some((page) => page.visibilityState === 'visible')) return
  const shown = await self.registration.getNotifications()
  const waits = shown.reduce((sum, one) => sum + (one.data?.waits ?? 0), 0)
  await (waits ? self.navigator.setAppBadge?.(waits) : self.navigator.clearAppBadge?.())
}

self.addEventListener('notificationclick', (event) => {
  event.notification.close()
  event.waitUntil(show(event.notification.data.url))
})

/** Brings a window of the page to the front, on what the notice was about, or opens one. */
async function show(hash) {
  const [page] = await self.clients.matchAll({ type: 'window', includeUncontrolled: true })
  if (!page) return self.clients.openWindow(`/${hash}`)
  page.postMessage({ type: 'open', hash })
  return page.focus()
}
