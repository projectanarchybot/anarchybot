/** Says something to the bot of a page, where the page came from, and goes there. */
import type { App } from '../lib/app.svelte'
import type { LivePage } from '../lib/protocol'
import { conversationHref, newId } from '../lib/route'

export function askBot(app: App, { agentId, conversationId }: LivePage, text: string): void {
  if (conversationId === undefined) {
    app.startConversation([agentId], { written: { text } })
    return
  }
  app.say(conversationId, text)
  location.hash = conversationHref(conversationId)
}

/** The routine "every day" makes, with the time the button asks for. */
export function everyDay(app: App, { agentId, title }: LivePage, ask: string, at: string): Promise<unknown> {
  const routine = {
    id: newId(),
    name: title,
    agentId,
    task: ask,
    on: true,
    when: { kind: 'clock' as const, days: [1, 2, 3, 4, 5, 6, 7], at },
    zone: Intl.DateTimeFormat().resolvedOptions().timeZone,
    where: 'same' as const,
  }
  return app.ask({ type: 'putRoutine', routine })
}
