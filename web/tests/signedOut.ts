import type { Page, WebSocketRoute } from '@playwright/test'
import type { ServerFrame, TabFrame, Workspace } from '../src/lib/protocol'

const project = { id: 'loja', name: 'loja', path: '~/loja' }

const workspace: Workspace = {
  project,
  projects: [{ ...project, conversations: 0 }],
  models: { claude: ['opus'], codex: ['gpt'] },
  agents: [{ id: 'nina', name: 'Nina', role: '', engine: 'claude', model: 'opus', shape: 'domes', color: 'orange' }],
  conversations: [],
  requests: [],
  live: [],
}

/** A program that lets no one in until its code is typed. `tries` answers each attempt in turn. */
export async function signedOut(page: Page, tries: { status: number; headers?: Record<string, string> }[] = []) {
  const seen: string[] = []
  let inside = false
  let open: WebSocketRoute | undefined
  await page.route('**/session', async (route) => {
    if (route.request().method() === 'GET') return route.fulfill({ status: inside ? 204 : 401 })
    seen.push((route.request().postDataJSON() as { code: string }).code)
    const answer = tries.shift() ?? { status: 204 }
    inside = answer.status === 204
    await route.fulfill(answer)
  })
  await page.routeWebSocket('/live', (socket) => {
    if (!inside) return void socket.close()
    open = socket
    socket.onMessage((data) => {
      if ((JSON.parse(String(data)) as TabFrame).type !== 'start') return
      const frames: ServerFrame[] = [
        { type: 'welcome', run: 'one' },
        { type: 'workspace', workspace },
      ]
      for (const frame of frames) socket.send(JSON.stringify(frame))
    })
  })
  return {
    /** The codes typed, in order. */
    seen,
    /** Ends the session, as another browser may. */
    end: async () => {
      inside = false
      await open?.close({ code: 1008 })
    },
  }
}
