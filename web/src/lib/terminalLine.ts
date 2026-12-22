import type { TerminalEvents, TerminalLine, Terminals } from './protocol'
import { keepOpen } from './socket'

/** Under the biggest frame the server takes, however much is pasted. */
const PIECE = 32 * 1024

/**
 * One socket to one terminal. What the screen says it showed is told to the server, which then gives more: a
 * slow browser slows the program that writes.
 */
export function connectTerminal(
  server: string,
  id: string,
  events: TerminalEvents,
  ask: (question: { type: 'terminals' }) => Promise<Terminals>,
): TerminalLine {
  const socket = keepOpen(
    server.replace(/live$/, `terminal/${encodeURIComponent(id)}`),
    (own) => {
      own.binaryType = 'arraybuffer'
      let replay = true
      own.onmessage = ({ data }) => {
        const bytes = new Uint8Array(data as ArrayBuffer)
        const first = replay
        replay = false
        events.output(bytes, first, () => {
          if (!first && own.readyState === WebSocket.OPEN) own.send(String(bytes.byteLength))
        })
      }
    },
    // The question waits for the connection with the server, so nothing is decided while it is away.
    () =>
      ask({ type: 'terminals' }).then(
        ({ list }) => list.includes(id),
        () => false,
      ),
    events.ended,
  )
  return {
    type(bytes) {
      for (let at = 0; at < bytes.length; at += PIECE) socket.send(bytes.slice(at, at + PIECE))
    },
    close: socket.close,
  }
}
