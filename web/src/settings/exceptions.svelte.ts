import { choosable } from '../lib/agents'
import type { App } from '../lib/app.svelte'
import { latest } from '../lib/latest.svelte'

/**
 * The bots a person is told of in their own way, whatever the channels say, and the ones that could
 * be. Asked again when `changed` moves, and when what is muted changes elsewhere.
 */
export function exceptionsOf(app: App, changed: () => unknown) {
  const choices = latest(() => {
    void app.order
    void changed()
    return () => app.ask({ type: 'noticeChoices' })
  })
  const bots = $derived(choosable(app.workspace?.agents ?? []))
  const own = $derived((choices.value ?? []).flatMap((choice) => bots.filter((bot) => bot.id === choice.agentId).map((bot) => ({ bot, choice }))))
  const others = $derived(bots.filter((bot) => !choices.value?.some((choice) => choice.agentId === bot.id)))
  return {
    get failure() {
      return choices.failure
    },
    get answered() {
      return choices.value !== undefined
    },
    get own() {
      return own
    },
    get others() {
      return others
    },
  }
}
