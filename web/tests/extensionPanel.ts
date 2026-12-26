import { expect, type Page } from '@playwright/test'
import type { ExtensionSaid, ExtensionTold } from '../src/lib/protocol'

/** The panel of the extension, built as it ships and served where a page can be given to it. */
export const PANEL = 'http://127.0.0.1:4175'

export type Imitated = {
  /** What the panel said, in order. */
  said: ExtensionSaid[]
  tell(message: ExtensionTold): void
}

/** The bot and the step of the drawing of "No seu Chrome". */
const RUI = { name: 'Rui', shape: 'burst', color: 'yellow' } as const
const READING: ExtensionTold = { type: 'doing', activity: { agentId: 'rui', state: 'working', since: 0, step: { kind: 'read', target: 'os horários' } } }

/**
 * The panel with a browser and a server both made up: the browser shows one tab, at `url` once
 * the person gave it, and the server answers as the real one does.
 */
export async function imitatedPanel(page: Page, { linked = true, url = 'https://cinema.exemplo.com/horarios' as string | null, site = undefined as string | undefined, code = null as string | null } = {}): Promise<Imitated> {
  await page.addInitScript(
    ({ linked, url, site, code }) => {
      const kept: Record<string, unknown> = linked ? { server: location.origin, key: 'k' } : {}
      const quiet = { addListener() {}, removeListener() {} }
      // A tab that was not given says no address.
      const tab = { id: 7, windowId: 1, active: true, incognito: false, status: 'complete', title: 'Horários', url: url ?? undefined }
      Object.assign(window, {
        chrome: {
          // `site` is what a build with a service of accounts says in its manifest, and `code` what the page in the tab answers.
          runtime: { id: 'imitated', onMessage: quiet, sendMessage: async () => {}, getManifest: () => ({ homepage_url: site }) },
          storage: {
            local: {
              get: async () => ({ ...kept }),
              set: async (items: object) => void Object.assign(kept, items),
              remove: async (keys: string[]) => keys.forEach((key) => delete kept[key]),
            },
          },
          tabs: {
            query: async () => [tab],
            get: async () => tab,
            create: async ({ url }: { url: string }) => void (document.documentElement.dataset.opened = url),
            sendMessage: async () => ({ done: true }),
            onActivated: quiet,
            onUpdated: quiet,
            onRemoved: quiet,
          },
          scripting: { executeScript: async ({ func }: { func?: unknown }) => (func ? [{ result: code }] : []) },
        },
      })
    },
    { linked, url, site, code },
  )
  const said: ExtensionSaid[] = []
  let tell: Imitated['tell'] = () => {}
  await page.routeWebSocket(/\/extension$/, (socket) => {
    tell = (message) => socket.send(JSON.stringify(message))
    socket.onMessage((data) => {
      const message = JSON.parse(String(data)) as ExtensionSaid
      said.push(message)
      if (message.type === 'link' && message.code !== '482913') tell({ type: 'refused' })
      else if (message.type === 'link') tell({ type: 'linked', key: 'k' })
      if (message.type === 'link' || message.type === 'hello') tell({ type: 'ready', bot: RUI })
      if (message.type === 'give') {
        tell({ type: 'given', bot: RUI, conversation: 'c1' })
        tell(READING)
      }
      if (message.type === 'take') tell({ type: 'ended' })
      if (message.type === 'keep') tell({ type: 'kept' })
    })
  })
  await page.goto(`${PANEL}/panel.html`)
  return { said, tell: (message) => tell(message) }
}

/** The state of the drawing: the bot in the tab, reading. */
export async function givenAsDrawn(page: Page): Promise<void> {
  await page.getByRole('button', { name: 'Resumir esta página' }).click()
  await expect(page.getByText('Lendo os horários')).toBeVisible()
}
