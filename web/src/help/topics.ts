import { choosable } from '../lib/agents'
import type { App } from '../lib/app.svelte'
import type { Workspace } from '../lib/protocol'
import { newAgentHref, newConversationHref, ROUTINES, settingsHref, type SettingsGroup } from '../lib/route'
import { hasGroup } from '../settings/groups'

/** The twelve short answers, which a bot reads too: the server takes them from the same files. */
export type HelpWords = typeof import('../lib/words/pages/help-pt.json')
export type Topic = keyof HelpWords

/** Where the button of an answer goes: nowhere for who has nothing there, who still reads the answer. */
export function destination(topic: Topic, app: App, workspace: Workspace): string | undefined {
  const bots = choosable(workspace.agents)
  const main = bots.find((one) => one.id === app.assistantId) ?? bots[0]
  const does = (href: string) => (app.participates ? href : undefined)
  const talk = does(main ? newConversationHref(main.id) : newAgentHref())
  const group = (name: SettingsGroup) => (hasGroup(app, name) ? settingsHref(name) : undefined)
  const places: Record<Topic, () => string | undefined> = {
    bot: () => does(newAgentHref()),
    ask: () => talk,
    photo: () => talk,
    routine: () => does(ROUTINES),
    call: () => settingsHref('aparencia'),
    notices: () => group('avisos'),
    app: () => group('avisos'),
    spend: () => group('limite'),
    look: () => settingsHref('aparencia'),
    passwords: () => group('senhas'),
    people: () => group('pessoas'),
    backup: () => group('backup'),
  }
  return places[topic]()
}
