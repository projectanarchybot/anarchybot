/** The coordinator starts on what the latest agent runs on, or else on the program with an account. */
import { choosable } from '../lib/agents'
import type { App } from '../lib/app.svelte'
import type { Engine, Workspace } from '../lib/protocol'

export function coordinator(app: App, workspace: Workspace): { engine: Engine; model: string } {
  const latest = choosable(workspace.agents).at(-1)
  if (latest) return { engine: latest.engine, model: latest.model }
  const engine = app.settings?.engines.find((one) => one.account)?.engine ?? 'claude'
  return { engine, model: workspace.models[engine][0] ?? '' }
}
