import type { App } from '../lib/app.svelte'
import type { ToolQuestion, ToolsStatus } from '../lib/protocol'

/** How the other tools stand, as the last answer said. */
class Tools {
  status = $state.raw<ToolsStatus>()

  async ask(app: App, question: Exclude<ToolQuestion, { type: 'tryTool' }>): Promise<void> {
    this.status = await app.ask(question)
  }
}

export const tools = new Tools()
