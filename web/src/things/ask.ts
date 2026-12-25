import { choosable } from '../lib/agents'
import type { App } from '../lib/app.svelte'
import { NEW_CONVERSATION, newConversationHref } from '../lib/route'

/** Who helps the person: the one they chose, or the first there is. */
export const helperOf = (app: App) => {
  const bots = choosable(app.workspace?.agents ?? [])
  return bots.find((one) => one.id === app.assistantId) ?? bots[0]
}

/**
 * Opens a new conversation with them, or with the bot `botId`, the request written and waiting for
 * the person to send it.
 */
export function askHelper(app: App, request: string, botId?: string): void {
  app.newRequest = request
  const helper = choosable(app.workspace?.agents ?? []).find((one) => one.id === botId) ?? helperOf(app)
  location.hash = helper ? newConversationHref(helper.id) : NEW_CONVERSATION
}
