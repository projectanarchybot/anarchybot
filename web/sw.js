// The service worker: it keeps the files of the program and shows the notices. Nothing else is kept or answered here: no
// page, conversation or file of the team, so a new version of the program is seen the next time the page is opened.

// The build lists here the files of the program. Their names carry a hash of their content, so a kept one is never old.
const ASSETS = /*assets*/ []
const CACHE = 'program'

self.addEventListener('install', (event) => {
  void self.skipWaiting()
  // Where the browser can, opening a page does not even wake this up.
  event.addRoutes?.({ condition: { requestMode: 'navigate' }, source: 'network' })?.catch(() => {})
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
  if (request.method === 'GET' && url.origin === location.origin && ASSETS.includes(url.pathname)) event.respondWith(kept(request))
})

async function kept(request) {
  const cache = await caches.open(CACHE)
  const found = await cache.match(request)
  if (found) return found
  const response = await fetch(request)
  if (response.ok) await cache.put(request, response.clone())
  return response
}

self.addEventListener('push', (event) => {
  const { title, body, tag, url } = event.data.json()
  // One of the same conversation takes the place of the one before, and is told again.
  const options = { body, tag, renotify: true, icon: '/icon-192.png', data: { url } }
  event.waitUntil(self.registration.showNotification(title, options))
})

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
