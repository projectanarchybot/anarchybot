import { expect, type Page } from '@playwright/test'

/**
 * A tool the person added before: no screen writes a command any more, so the server is told of it
 * over the connection of the page, as the screen told it.
 */
export async function toolThere(page: Page, name: string, command: string): Promise<void> {
  const refused = await page.evaluate(
    (tool) =>
      new Promise<string | undefined>((done) => {
        const socket = new WebSocket(`ws://${location.host}/live`)
        socket.onopen = () => {
          socket.send(JSON.stringify({ type: 'start', open: [] }))
          socket.send(JSON.stringify({ type: 'saveTool', request: 1, ...tool }))
        }
        socket.onmessage = ({ data }) => {
          const frame = JSON.parse(String(data)) as { type: string; request?: number; reason?: string }
          if (frame.type !== 'reply' || frame.request !== 1) return
          socket.close()
          done(frame.reason)
        }
      }),
    { name, command },
  )
  expect(refused).toBeUndefined()
}
