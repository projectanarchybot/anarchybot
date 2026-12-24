// What goes on by itself after the page is loaded again: a big file sent in pieces, each with its
// place, which also goes on after the network falls, and what was said while files were on the way.
import { Refusal, type Order } from './protocol'
import { KEPT, PIECE, WAITING, refusalOf } from './server'

/** The longest wait between tries while the network is away. */
const LONGEST_WAIT_MS = 15_000

export type Destination = { name: string; conversation?: string }

export type Following = {
  /** An upload that was already begun. */
  id?: string
  signal: AbortSignal
  begun?: (id: string) => void
  progress?: (sent: number) => void
}

async function asked(address: string, init: RequestInit): Promise<Response> {
  const response = await fetch(address, init)
  // A piece that begins elsewhere is answered so, and the server is asked where.
  if (!response.ok && !(response.status === 409 && init.method === 'PUT')) throw new Refusal(refusalOf(response.status), 'not kept')
  return response
}

/** Sends what is missing of `file` and says what the server made of it. */
export async function sendInPieces<T>(file: Blob, to: Destination, following: Following): Promise<T> {
  const { signal, progress } = following
  const query = new URLSearchParams({ name: to.name, bytes: String(file.size), ...(to.conversation && { conversation: to.conversation }) })
  let id = following.id
  let at: number | undefined
  let wait = 1000
  for (;;) {
    try {
      if (id === undefined) {
        id = ((await (await asked(`/uploads?${query}`, { method: 'POST', signal })).json()) as { id: string }).id
        at = 0
        following.begun?.(id)
      }
      at ??= ((await (await asked(`/uploads/${id}`, { signal })).json()) as { received: number }).received
      progress?.(at)
      if (at >= file.size) return (await (await asked(`/uploads/${id}/done`, { method: 'POST', signal })).json()) as T
      const end = Math.min(at + PIECE, file.size)
      const { status } = await asked(`/uploads/${id}?at=${at}`, { method: 'PUT', body: file.slice(at, end), signal })
      at = status === 409 ? undefined : end
      wait = 1000
    } catch (error) {
      // A refusal is final; anything else is the network, which comes back.
      if (signal.aborted || error instanceof Refusal) throw error
      at = undefined
      await new Promise((resolve) => setTimeout(resolve, wait))
      wait = Math.min(2 * wait, LONGEST_WAIT_MS)
    }
  }
}

/** Gives the upload up, and what arrived of it goes. */
export const giveUp = (id: string): Promise<unknown> => fetch(`/uploads/${id}`, { method: 'DELETE' }).catch(() => undefined)

export type KeptSending = { id: string; file: Blob; to: Destination }

const keyOf = (id: string) => `/${KEPT}/${id}`

/** Only where the browser has a cache, which is under HTTPS or on this computer: elsewhere a reload ends the upload. */
export async function keepSending({ id, file, to }: KeptSending): Promise<void> {
  if (!('caches' in window)) return
  const headers = { 'x-to': encodeURIComponent(JSON.stringify(to)) }
  // No room to keep it is no reason to stop sending it.
  await (await caches.open(KEPT)).put(keyOf(id), new Response(file, { headers })).catch(() => undefined)
}

export async function forgetSending(id: string): Promise<void> {
  if ('caches' in window) await (await caches.open(KEPT)).delete(keyOf(id))
}

export async function keptSendings(): Promise<KeptSending[]> {
  if (!('caches' in window)) return []
  const cache = await caches.open(KEPT)
  const found = await Promise.all(
    (await cache.keys()).map(async (request) => {
      const response = await cache.match(request)
      if (!response) return undefined
      const to = JSON.parse(decodeURIComponent(response.headers.get('x-to') ?? '')) as Destination
      return { id: new URL(request.url).pathname.split('/').pop()!, file: await response.blob(), to }
    }),
  )
  return found.filter((one) => one !== undefined)
}

export type KeptWaiting = { by?: string; commands: Order[]; files: File[] }

/** Lets go of each conversation this tab holds, so that no other tab says its messages meanwhile. */
const owned = new Map<string, () => void>()
const lockOf = (conversationId: string) => `${WAITING}:${conversationId}`
const waitingAt = (conversationId: string) => `/${WAITING}/${conversationId}`
/** One write after the other, so that the last one is what stays. */
let written: Promise<unknown> = Promise.resolve()

/** Keeps what a conversation waits with; without a message in it, forgets. */
export function keepWaiting(conversationId: string, waiting?: KeptWaiting): void {
  written = written
    .then(async () => {
      const cache = await caches.open(WAITING)
      if (!waiting?.commands.length) {
        await cache.delete(waitingAt(conversationId))
        owned.get(conversationId)?.()
        owned.delete(conversationId)
        return
      }
      if (!owned.has(conversationId)) {
        await new Promise<void>((taken) => {
          void navigator.locks.request(lockOf(conversationId), () => new Promise<void>((release) => {
            owned.set(conversationId, release)
            taken()
          }))
        })
      }
      const form = new FormData()
      form.append('said', JSON.stringify({ by: waiting.by, commands: waiting.commands }))
      for (const file of waiting.files) form.append('file', file)
      await cache.put(waitingAt(conversationId), new Response(form))
    })
    // No room to keep it is no reason to stop sending.
    .catch(() => undefined)
}

/** What was left waiting by a page that is gone. */
export async function keptWaiting(): Promise<(KeptWaiting & { conversationId: string })[]> {
  const cache = await caches.open(WAITING)
  const held = new Set((await navigator.locks.query()).held?.map((lock) => lock.name))
  const found = await Promise.all(
    (await cache.keys()).map(async (request) => {
      const conversationId = new URL(request.url).pathname.split('/').pop()!
      if (held.has(lockOf(conversationId))) return undefined
      const form = await (await cache.match(request))?.formData()
      if (!form) return undefined
      const said = JSON.parse(form.get('said') as string) as Omit<KeptWaiting, 'files'>
      return { ...said, conversationId, files: form.getAll('file') as File[] }
    }),
  )
  return found.filter((one) => one !== undefined)
}
