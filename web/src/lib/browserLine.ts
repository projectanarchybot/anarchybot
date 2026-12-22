import type { BrowserCommand, BrowserEvents, BrowserLine, BrowserTold } from './protocol'
import { keepOpen } from './socket'

/** One socket to the browser of one conversation. The next picture comes once the last was drawn. */
export function connectBrowser(server: string, conversationId: string, events: BrowserEvents): BrowserLine {
  /** Said again on a new socket. */
  let size: string | undefined
  const socket = keepOpen(
    server.replace(/live$/, `browser/${encodeURIComponent(conversationId)}`),
    (own) => {
      own.onopen = () => {
        events.connected(true)
        if (size) own.send(size)
      }
      own.onerror = () => events.connected(false)
      own.onmessage = ({ data }) => {
        if (typeof data === 'string') events.told(JSON.parse(data) as BrowserTold)
        else
          events.picture(data as Blob, () => {
            if (own.readyState === WebSocket.OPEN) own.send(JSON.stringify({ type: 'shown' }))
          })
      }
    },
    () => Promise.resolve(true),
    () => {},
  )
  return {
    send(command: BrowserCommand) {
      const said = JSON.stringify(command)
      if (command.type === 'size') size = said
      socket.send(said)
    },
    close: socket.close,
  }
}
