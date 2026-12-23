/** How a change of a setting is said and drawn, for the row under an answer and for the request. */
import { appOf, type AppKey } from '../lib/apps'
import { capitalized } from '../lib/page-format'
import { t } from '../lib/page-texts'
import type { AgentColor, Proposed } from '../lib/protocol'
import { AGENTS, EMAIL, SETTINGS, settingsHref, type SettingsGroup } from '../lib/route'
import type { IconName } from '../ui/icons'

const NOTICES = 'notices'
/** How the name of an app comes in what was moved, so that it is told from a bot of that name. */
const APP = 'app:'

const appIn = (name?: string): AppKey | undefined => (name?.startsWith(APP) ? (name.slice(APP.length) as AppKey) : undefined)

/** A pin is kept with the place it was at, which where it ended does not say. */
export const endedAt = (setting: string, value: string): string => (setting === 'pin' ? value.split(':')[0]! : value)

/** A value where it stands alone, before and after an arrow. */
export const sideOf = (setting: string, value: string): string => capitalized(valueOf(setting, value))

/** `name` of a notice is its way and kind: `push.answers`. */
export function labelOf(setting: string, name?: string): string {
  const label = t.adjust.names[setting] ?? setting
  const app = appIn(name)
  if (app) return t.apps[app]
  if (setting !== NOTICES || !name) return name ?? label
  const [way = '', kind = ''] = name.split('.')
  return `${label} ${t.adjust.kinds[kind] ?? kind} ${t.adjust.ways[way] ?? way}`
}

const hour = (text: string): string => text.replace(/^0/, '')

export function valueOf(setting: string, value: string): string {
  const [word = '', rest] = value.split(':')
  if (setting === 'pin') return word === 'on' ? t.adjust.pinned : rest ? t.adjust.inList(Number(rest)) : t.adjust.unpinned
  if (setting === 'place' && rest) return word === 'at' ? t.adjust.inList(Number(rest)) : t.adjust.ahead(rest)
  if (setting === 'routine' || setting === 'automation') return t.adjust.ofRoutine[value] ?? value
  if (setting === 'answer_length' && value === 'complete') return t.adjust.completeAnswers
  if (setting === 'routine_days') return value.split(',').map((day) => t.adjust.weekdays[Number(day) - 1]).join(', ')
  if (setting === 'quiet' && value.includes('-')) {
    const [from = '', to = ''] = value.split('-')
    return t.adjust.hours(hour(from), hour(to))
  }
  if (setting === 'calls_me' || setting.endsWith('_bot') || setting === 'routine_time') return value
  if (setting === 'time_zone' && value !== 'auto') return value.replaceAll('_', ' ')
  return t.adjust.values[value] ?? value
}

export function lookOf(setting: string, name?: string): { icon: IconName; color: AgentColor | 'red' } {
  const app = appIn(name)
  if (app) return appOf(app)
  if (setting === 'pin' || setting === 'place') return { icon: 'messageCircle', color: 'green' }
  if (setting === 'quiet' || setting.startsWith('routine')) return { icon: 'alarmClock', color: 'blue' }
  if (setting.startsWith('automation')) return { icon: 'zap', color: 'orange' }
  if (setting === 'flow') return { icon: 'waypoints', color: 'pink' }
  if (['keys', 'accounts', 'mail_account', 'people', 'terminal', 'autonomy'].includes(setting)) return { icon: 'shield', color: 'blue' }
  return { icon: 'settings', color: 'green' }
}

const GROUPS: Record<string, SettingsGroup> = {
  keys: 'cofre',
  accounts: 'modelos',
  models: 'modelos',
  people: 'pessoas',
  terminal: 'acesso',
  export: 'backup',
  providers: 'servicos',
  connectors: 'conectores',
  spending: 'limite',
}

/** What is changed in the cards of the general settings, which are on the page itself. */
const GENERAL = ['outside_content', 'program', 'restart', 'running', 'bot_defaults']

/** Where only the person changes it, and how that place is named. Absent for what is not of a screen. */
export function placeOf(setting: string): { href: string; where: string } | undefined {
  if (setting === 'mail_account') return { href: EMAIL, where: t.adjust.inPage(t.adjust.mail) }
  if (setting === 'autonomy') return { href: AGENTS, where: t.adjust.inPage(t.adjust.bots) }
  if (GENERAL.includes(setting)) return { href: SETTINGS, where: t.adjust.inSettings }
  const group = GROUPS[setting]
  return group && { href: settingsHref(group), where: t.adjust.inSettings }
}

/** The verb of the button that says yes. */
export function verbOf({ after }: Proposed): string {
  return t.adjust.verbs[after === 'on' || after === 'off' || after === 'removed' ? after : 'change']
}

/** One line, where a request is listed with others. */
export function lineOf({ setting, name, before, after }: Proposed): string {
  return `${labelOf(setting, name)}: ${sideOf(setting, before)} → ${sideOf(setting, after)}`
}
