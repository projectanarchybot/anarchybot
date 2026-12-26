import type { Page, WebSocketRoute } from '@playwright/test'
import type { Door, ServerFrame, TabFrame, Workspace } from '../src/lib/protocol'

const project = { id: 'loja', name: 'loja', path: '~/loja' }

const workspace: Workspace = {
  project,
  projects: [{ ...project, conversations: 0 }],
  models: { claude: ['opus'], codex: ['gpt'] },
  agents: [{ id: 'nina', name: 'Nina', role: '', engine: 'claude', model: 'opus', shape: 'arch', color: 'orange' }],
  conversations: [],
  requests: [],
  live: [],
}

/** A program that lets no one in until its code is typed. `tries` answers each attempt in turn. */
export async function signedOut(page: Page, tries: { status: number; headers?: Record<string, string> }[] = [], arrival?: Door['arrival'], sure?: string) {
  /** How the door of the account answers, when the program is reached through one. */
  let door: Door | undefined = arrival && { door: 'account', arrival, computer: 'Casa', site: 'https://exemplo.com/', sure }
  const seen: string[] = []
  let inside = false
  let open: WebSocketRoute | undefined
  await page.route('**/session', async (route) => {
    if (route.request().method() === 'GET') return route.fulfill(inside ? { status: 204 } : { status: 401, ...(door && { json: door }) })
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
    /** The person answers on a device already in. */
    answer: (yes: boolean) => {
      if (yes) inside = true
      else if (door) door = { ...door, arrival: 'refused' }
    },
    /** Ends the session, as another browser may. */
    end: async () => {
      inside = false
      await open?.close({ code: 1008 })
    },
  }
}
