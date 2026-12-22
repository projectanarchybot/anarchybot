/** This browser as a place to be told, through the push service of its maker. */
import { install, isIphone } from './install.svelte'

/** `ready`, or why notices cannot be turned on here. */
export type PushSupport = 'ready' | 'insecure' | 'installFirst' | 'unsupported' | 'blocked'

export function pushSupport(): PushSupport {
  // Over plain http on an address, the browser hides everything this needs.
  if (!window.isSecureContext) return 'insecure'
  if (isIphone && !install.installed) return 'installFirst'
  if (!('serviceWorker' in navigator && 'PushManager' in window && 'Notification' in window)) return 'unsupported'
  return Notification.permission === 'denied' ? 'blocked' : 'ready'
}

export const registerWorker = (): Promise<ServiceWorkerRegistration> => navigator.serviceWorker.register('/sw.js')

const bytes = (base64url: string): Uint8Array<ArrayBuffer> =>
  Uint8Array.from(atob(base64url.replaceAll('-', '+').replaceAll('_', '/')), (letter) => letter.charCodeAt(0))

const isOf = (subscription: PushSubscription, key: Uint8Array): boolean => {
  const used = new Uint8Array(subscription.options.applicationServerKey ?? new ArrayBuffer(0))
  return used.length === key.length && used.every((byte, at) => byte === key[at])
}

async function current(): Promise<PushSubscription | null> {
  await registerWorker()
  return (await navigator.serviceWorker.ready).pushManager.getSubscription()
}

/** Asks for the permission, so only from a click. Nothing comes back when it is not given. */
export async function subscribePush(pushKey: string): Promise<{ endpoint: string; p256dh: string; auth: string } | undefined> {
  // Before anything else is waited for, while the click still counts.
  if ((await Notification.requestPermission()) !== 'granted') return undefined
  const key = bytes(pushKey)
  let subscription = await current()
  // One made for a server that has another key now would never be reached.
  if (subscription && !isOf(subscription, key)) {
    await subscription.unsubscribe()
    subscription = null
  }
  const registration = await navigator.serviceWorker.ready
  subscription ??= await registration.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: key })
  const { endpoint, keys } = subscription.toJSON()
  return { endpoint: endpoint ?? '', p256dh: keys?.p256dh ?? '', auth: keys?.auth ?? '' }
}

export async function unsubscribePush(): Promise<void> {
  await (await current())?.unsubscribe()
}
