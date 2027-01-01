import type { Page, WebSocketRoute } from '@playwright/test'
import type { AccountStanding, Door, HomeStanding, ServerFrame, TabFrame, Workspace } from '../src/lib/protocol'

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

export const SITE = 'https://exemplo.com/'

/** How the door of an address of the server answers. */
type Home = Omit<HomeStanding, 'door'>

/** A program that lets no one in until it is said to. At an address of the server unless `arrival` says it is reached through an account. */
export async function signedOut(page: Page, arrival?: AccountStanding['arrival'], sure?: string, home: Home = { joined: true, here: false, site: SITE }) {
  let door: Door = arrival ? { door: 'account', arrival, computer: 'Casa', site: SITE, sure } : { door: 'home', ...home }
  let inside = false
  let open: WebSocketRoute | undefined
  await page.route('**/session', async (route) => {
    if (route.request().method() === 'GET') return route.fulfill(inside ? { status: 204 } : { status: 401, json: door })
    // What the link of an invitation sends.
    inside = true
    await route.fulfill({ status: 204 })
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
    /** The person answers on a device already in, or this browser is let in by another way. */
    answer: (yes: boolean) => {
      if (yes) inside = true
      else if (door.door === 'account') door = { ...door, arrival: 'refused' }
    },
    /** Ends the session, as another browser may. */
    end: async () => {
      inside = false
      await open?.close({ code: 1008 })
    },
  }
}
