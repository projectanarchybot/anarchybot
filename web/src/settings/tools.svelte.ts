import type { App } from '../lib/app.svelte'
import type { ToolQuestion, ToolsStatus } from '../lib/protocol'
import { isCliEngine } from '../lib/texts'
import { markOf } from '../ui/brands'

/** How the other tools stand, as the last answer said. */
class Tools {
  status = $state.raw<ToolsStatus>()

  /** The installation of Claude Code or Codex that runs, or failed. They are shown with the accounts. */
  get program() {
    const installing = this.status?.installing
    return installing && isCliEngine(installing.id) ? installing : undefined
  }

  async ask(app: App, question: Exclude<ToolQuestion, { type: 'tryTool' }>): Promise<void> {
    this.status = await app.ask(question)
  }
}

export const tools = new Tools()

/** How often the server is asked how an installation goes. */
const EVERY_MS = 700

/** Asks how an installation goes while one runs. Called by a component as it is made. */
export function followInstall(app: App): void {
  $effect(() => {
    const installing = tools.status?.installing
    if (!installing || installing.failed) return
    // Each answer brings the next question.
    const timer = setTimeout(() => void tools.ask(app, { type: 'tools' }).catch(() => {}), EVERY_MS)
    return () => clearTimeout(timer)
  })
}

/** What stands before the name of a tool: its mark, or the drawing of one that the person added. */
export const toolLead = (id: string) => ({ icon: 'squareTerminal', tone: 'violet', mark: markOf(id) }) as const
