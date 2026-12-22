const RETRY_MS = 1000

export type KeptSocket = {
  /** Nothing is kept for later: what is said while it is away is lost. */
  send(data: string | Uint8Array<ArrayBuffer>): void
  close(): void
}

/** A socket opened again when it falls, while what it leads to is still there. */
export function keepOpen(
  address: string,
  setUp: (socket: WebSocket) => void,
  stillThere: () => Promise<boolean>,
  gone: () => void,
): KeptSocket {
  let socket: WebSocket
  let closed = false
  let retry: ReturnType<typeof setTimeout> | undefined

  function connect(): void {
    socket = new WebSocket(address)
    setUp(socket)
    socket.onclose = () => {
      if (!closed) retry = setTimeout(() => void again(), RETRY_MS)
    }
  }

  async function again(): Promise<void> {
    const there = await stillThere()
    if (closed) return
    if (there) connect()
    else gone()
  }

  connect()
  return {
    send(data) {
      if (socket.readyState === WebSocket.OPEN) socket.send(data)
    },
    close() {
      closed = true
      clearTimeout(retry)
      socket.close()
    },
  }
}
