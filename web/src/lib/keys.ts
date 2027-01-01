/** What the keys to dictate and to change bot do. The page imports it only once one of them is pressed. */
import { conversationWith } from './agents'
import type { App } from './app.svelte'
import { listedBots } from './arranged'
import { conversationHref } from './route'
import type { KeyAction } from './way'

/** The last on screen is the one in front: a dialog comes after the field of the page. */
const lastShown = (selector: string): HTMLButtonElement | undefined =>
  [...document.querySelectorAll<HTMLButtonElement>(selector)].findLast((button) => button.getClientRects().length > 0)

/** Ends the dictation that goes on, or begins one in the field in front. */
function dictate(): void {
  ;(lastShown('[data-talk-done] button') ?? lastShown('[data-talk] button'))?.click()
}

/** To the conversation of the bot after, or before, among those that have one, in the order they are listed. */
function otherBot(app: App, step: 1 | -1): void {
  const { workspace } = app
  if (!workspace) return
  const bots = listedBots(workspace.agents, app.order, app.assistantId).flatMap((bot) => {
    const conversation = conversationWith(workspace, bot.id)
    return conversation ? [{ bot: bot.id, conversation: conversation.id }] : []
  })
  const here = app.current?.agentIds
  const at = bots.findIndex((one) => here?.length === 1 && one.bot === here[0])
  // From a page of no bot, the keys lead to the first one, or to the last.
  const from = at >= 0 ? at : step > 0 ? -1 : 0
  const next = bots[(from + step + bots.length) % bots.length]
  if (next) location.hash = conversationHref(next.conversation)
}

export function pressed(app: App, action: KeyAction): void {
  if (action === 'dictate') dictate()
  else otherBot(app, action === 'next' ? 1 : -1)
}
