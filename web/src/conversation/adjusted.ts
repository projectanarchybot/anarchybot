/** How a change of a setting is said and drawn, for the row under an answer and for the request. */
import { appOf, type AppKey } from '../lib/apps'
import { usd } from '../lib/format'
import { effortName } from '../lib/page-agents'
import { capitalized, shortDay } from '../lib/page-format'
import { t } from '../lib/page-texts'
import type { Adjustment, AgentColor, Proposed, Scene } from '../lib/protocol'
import { AGENTS, EMAIL, settingsHref, type SettingsGroup, type SettingsSection } from '../lib/route'
import type { IconName } from '../ui/icons'

const NOTICES = 'notices'
/** How the name of an app comes in what was moved, so that it is told from a bot of that name. */
const APP = 'app:'

/** The row or card that stands for several changes. */
const MANY = 'many'
/** A line that says where a bot goes when what it uses is turned off. */
const MOVES = 'moves'
const UNTIL = 'until:'

const appIn = (name?: string): AppKey | undefined => (name?.startsWith(APP) ? (name.slice(APP.length) as AppKey) : undefined)

/** A pin is kept with the place it was at, which where it ended does not say. */
const endedAt = (setting: string, value: string): string => (setting === 'pin' ? value.split(':')[0]! : value)

/** A value where it stands alone, before and after an arrow. */
export const sideOf = (setting: string, value: string): string => capitalized(valueOf(setting, value))

/** `name` of a notice is its way and kind: `push.answers`. */
export function labelOf(setting: string, name?: string): string {
  const label = t.adjust.names[setting] ?? setting
  const app = appIn(name)
  if (app) return t.apps[app]
  if (setting === 'bot_tools' && name) {
    const [bot = '', tool = ''] = name.split('/')
    return `${bot}: ${t.form.toolNames[tool as keyof typeof t.form.toolNames] ?? tool}`
  }
  if (setting !== NOTICES || !name) return name ?? label
  const [way = '', kind = ''] = name.split('.')
  return `${label} ${t.adjust.kinds[kind] ?? kind} ${t.adjust.ways[way] ?? way}`
}

const hour = (text: string): string => text.replace(/^0/, '')

export function valueOf(setting: string, value: string): string {
  const [word = '', rest] = value.split(':')
  if (setting === MOVES) return value || t.adjust.stopped
  if (value.startsWith(UNTIL)) return t.adjust.until(shortDay(new Date(`${value.slice(UNTIL.length)}T00:00`)))
  if (setting === 'routine_model' && value === 'bot') return t.inside.sameAsBot
  if (setting === 'routine_missed') return t.routinesPage.missedWhen[value as keyof typeof t.routinesPage.missedWhen]
  if (setting === 'routine_per_day' && value === 'off') return t.routinesPage.noMost
  if (setting === 'routine_window' && value === 'off') return t.routinesPage.allDay
  if (setting === 'routine_bots') return value.replaceAll(',', ', ')
  if ((setting === 'road_time' && value !== 'off') || setting === 'routine_limit') return `${value} min`
  if (['bot_model', 'reserve_bot', 'routine_model'].includes(setting) && value.includes(':')) {
    return capitalized(rest!.replace(/^@[^:]*:/, '') || value.split(':').pop() || word)
  }
  if (setting === 'background') return value === 'off' ? t.background.none : (t.background.scenes[value as Scene] ?? value)
  if (setting === 'bot_effort') return value === 'default' ? t.inside.effortOfModel : effortName(value)
  if (setting === 'limit_month' || setting === 'limit_day') return value === 'off' ? t.adjust.values.off! : usd(Number(value))
  if (setting === 'kept_part') return `${value}%`
  if (['new_bot', 'bot_name', 'account_in_use'].includes(setting)) return value === 'removed' ? t.adjust.values.removed! : value
  if (setting === 'pin') return word === 'on' ? t.adjust.pinned : rest ? t.adjust.inList(Number(rest)) : t.adjust.unpinned
  if (setting === 'place' && rest) return word === 'at' ? t.adjust.inList(Number(rest)) : t.adjust.ahead(rest)
  if (setting === 'routine' || setting === 'automation') return t.adjust.ofRoutine[value] ?? value
  if (setting === 'answer_length' && value === 'complete') return t.adjust.completeAnswers
  if (setting === 'routine_days') return value.split(',').map((day) => t.adjust.weekdays[Number(day) - 1]).join(', ')
  if ((setting === 'quiet' || setting === 'routine_window') && value.includes('-')) {
    const [from = '', to = ''] = value.split('-')
    return t.adjust.hours(hour(from), hour(to))
  }
  if (setting === 'calls_me' || setting.endsWith('_bot') && value !== 'off' || setting === 'routine_time') return value
  if (setting === 'time_zone' && value !== 'auto') return value.replaceAll('_', ' ')
  return t.adjust.values[value] ?? value
}

export function lookOf(setting: string, name?: string): { icon: IconName; color: AgentColor | 'red' } {
  const app = appIn(name)
  if (app) return appOf(app)
  if (setting === 'pin' || setting === 'place') return { icon: 'messageCircle', color: 'green' }
  if (setting === 'background') return { icon: 'image', color: 'blue' }
  if (setting === 'listed' || setting === 'ticked') return appOf('listas')
  if (['quiet', 'silence', 'reminded'].includes(setting) || setting.startsWith('routine')) return { icon: 'alarmClock', color: 'blue' }
  if (setting.startsWith('automation')) return { icon: 'zap', color: 'orange' }
  if (setting === 'flow') return { icon: 'waypoints', color: 'pink' }
  if (['keys', 'accounts', 'mail_account', 'people', 'terminal', 'autonomy', 'bot_tools'].includes(setting)) return { icon: 'shield', color: 'blue' }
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

/** What is changed in the cards of the general settings, and the section each is in. */
const GENERAL: Record<string, SettingsSection> = {
  outside_content: 'bots',
  running: 'bots',
  program: 'servidor',
  restart: 'servidor',
  bot_defaults: 'provedores',
}

/** Where only the person changes it, and how that place is named. Absent for what is not of a screen. */
export function placeOf(setting: string): { href: string; where: string } | undefined {
  if (setting === 'mail_account') return { href: EMAIL, where: t.adjust.inPage(t.adjust.mail) }
  if (setting === 'autonomy' || setting === 'bot_tools') return { href: AGENTS, where: t.adjust.inPage(t.adjust.bots) }
  const group = GENERAL[setting] ?? GROUPS[setting]
  return group && { href: settingsHref(group), where: t.adjust.inSettings }
}

/** The verb of the button that says yes. */
export function verbOf({ setting, after }: Proposed): string {
  if (setting === 'new_bot') return t.adjust.verbs.create
  if (setting === 'service' && after === 'off') return t.adjust.verbs.switchOff
  return t.adjust.verbs[after === 'on' || after === 'off' || after === 'removed' ? after : 'change']
}

/** What a card asks a yes for. */
export function titleOf(change: Proposed): string {
  const { setting, name, after, also } = change
  if (setting === MANY) return name ?? t.adjust.changes(also?.length ?? 0)
  if (setting === 'service' && name) return t.adjust.switched[after === 'off' ? 'off' : 'on'](name)
  return `${verbOf(change)} ${labelOf(setting, name)}`
}

/** The lines of a card. A card of one change names the setting, its title the thing; where
 * there is more than one, each line names what it is of. */
export function linesOf(change: Proposed): { label: string; before?: string; after: string }[] {
  const { setting, also = [] } = change
  const own = setting === MANY ? [] : [change]
  return [...own, ...also].map((line) => ({
    label:
      (also.length === 0 && line.setting !== 'service') || line.setting === 'new_bot'
        ? (t.adjust.names[line.setting] ?? line.setting)
        : labelOf(line.setting, line.name),
    // What did not exist has nothing it was before.
    before: line.before === '' && line.setting !== MOVES ? undefined : sideOf(line.setting, line.before),
    after: sideOf(line.setting, line.after),
  }))
}

/** One line, where a request is listed with others. */
export function lineOf(change: Proposed): string {
  if (change.setting === MANY) return titleOf(change)
  const { setting, name, before, after } = change
  const to = sideOf(setting, after)
  return `${labelOf(setting, name)}: ${before === '' ? to : `${sideOf(setting, before)} → ${to}`}`
}

type Row = { title: string; detail: string; since: (now: string) => string }

/** How a change that was made is said under the answer. */
export function rowOf({ setting, name, before = '', after = '' }: Adjustment): Row {
  const done = t.adjust.done[setting]
  if (done) {
    const title = setting === MANY ? (name ?? t.adjust.changes(Number(after))) : (name ?? after)
    return { title, detail: done, since: () => t.adjust.changed }
  }
  return {
    title: `${labelOf(setting, name)}: ${valueOf(setting, endedAt(setting, after))}`,
    detail: t.adjust.was(valueOf(setting, before)),
    since: (now) => t.adjust.changedSince(valueOf(setting, now)),
  }
}
