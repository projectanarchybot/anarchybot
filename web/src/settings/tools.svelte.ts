import type { App } from '../lib/app.svelte'
import type { ToolQuestion, ToolsStatus } from '../lib/protocol'
import { markOf } from '../ui/brands'

/** How the other tools stand, as the last answer said. */
class Tools {
  status = $state.raw<ToolsStatus>()

  async ask(app: App, question: Exclude<ToolQuestion, { type: 'tryTool' }>): Promise<void> {
    this.status = await app.ask(question)
  }
}

export const tools = new Tools()

/** What stands before the name of a tool: its mark, or the drawing of one that the person added. */
export const toolLead = (id: string) => ({ icon: 'squareTerminal', tone: 'violet', mark: markOf(id) }) as const
