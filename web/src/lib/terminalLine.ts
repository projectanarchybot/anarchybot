import type { TerminalEvents, TerminalLine, Terminals } from './protocol'

const RETRY_MS = 1000
/** Under the biggest frame the server takes, however much is pasted. */
const PIECE = 32 * 1024

/**
 * One socket to one terminal, opened again when it falls while the terminal is still there. What the screen says
 * it showed is told to the server, which then gives more: a slow browser slows the program that writes.
 */
export function connectTerminal(
  server: string,
  id: string,
  events: TerminalEvents,
  ask: (question: { type: 'terminals' }) => Promise<Terminals>,
): TerminalLine {
  const address = server.replace(/live$/, `terminal/${encodeURIComponent(id)}`)
  let socket: WebSocket
  let closed = false
  let retry: ReturnType<typeof setTimeout> | undefined

  function connect(): void {
    const own = (socket = new WebSocket(address))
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
    own.onclose = () => {
      if (!closed) retry = setTimeout(() => void again(), RETRY_MS)
    }
  }

  async function again(): Promise<void> {
    // The question waits for the connection with the server, so nothing is decided while it is away.
    const there = await ask({ type: 'terminals' }).then(
      ({ list }) => list.includes(id),
      () => false,
    )
    if (closed) return
    if (there) connect()
    else events.ended()
  }

  connect()
  return {
    type(bytes) {
      if (socket.readyState !== WebSocket.OPEN) return
      for (let at = 0; at < bytes.length; at += PIECE) socket.send(bytes.slice(at, at + PIECE))
    },
    close() {
      closed = true
      clearTimeout(retry)
      socket.close()
    },
  }
}
