/** The key of this extension, the server it is of, and the only channel between the two. */
import { CONTRACT, type ExtensionSaid, type ExtensionTold } from '../web/src/lib/protocol'

export type Linked = { server: string; key: string }

export async function linked(): Promise<Linked | undefined> {
  const { server, key } = await chrome.storage.local.get(['server', 'key'])
  return typeof server === 'string' && typeof key === 'string' ? { server, key } : undefined
}

export const keepLink = (link: Linked): Promise<void> => chrome.storage.local.set(link)
export const forgetLink = (): Promise<void> => chrome.storage.local.remove(['server', 'key'])

/** The address of the program as typed, without a path. Without a scheme it is the one of this computer's kind. */
export function serverOf(typed: string): string | undefined {
  const written = typed.trim()
  try {
    const url = new URL(written.includes('://') ? written : `http://${written}`)
    return url.protocol === 'http:' || url.protocol === 'https:' ? url.origin : undefined
  } catch {
    return undefined
  }
}

export type Channel = { say(said: ExtensionSaid): void; close(): void }

/** `first` says who this is: a code, or the key. `closed` is told only of an end that was not asked for. */
export function channel(server: string, first: ExtensionSaid, told: (heard: ExtensionTold) => void, closed: () => void): Channel {
  const socket = new WebSocket(`${server.replace(/^http/, 'ws')}/extension`)
  socket.onopen = () => socket.send(JSON.stringify({ ...first, contract: CONTRACT }))
  socket.onmessage = ({ data }: MessageEvent<string>) => told(JSON.parse(data) as ExtensionTold)
  socket.onclose = closed
  return {
    say: (said) => {
      if (socket.readyState === WebSocket.OPEN) socket.send(JSON.stringify(said))
    },
    close: () => {
      socket.onclose = null
      socket.close()
    },
  }
}
