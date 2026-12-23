/** How a change of a setting is said and drawn, for the row under an answer and for the request. */
import { capitalized } from '../lib/page-format'
import { t } from '../lib/page-texts'
import type { AgentColor, Proposed } from '../lib/protocol'
import { AGENTS, EMAIL, settingsHref, type SettingsGroup } from '../lib/route'
import type { IconName } from '../ui/icons'

const NOTICES = 'notices'

/** A value where it stands alone, before and after an arrow. */
export const sideOf = (setting: string, value: string): string => capitalized(valueOf(setting, value))

/** `name` of a notice is its way and kind: `push.answers`. */
export function labelOf(setting: string, name?: string): string {
  const label = t.adjust.names[setting] ?? setting
  if (setting !== NOTICES || !name) return name ?? label
  const [way = '', kind = ''] = name.split('.')
  return `${label} ${t.adjust.kinds[kind] ?? kind} ${t.adjust.ways[way] ?? way}`
}

const hour = (text: string): string => text.replace(/^0/, '')

export function valueOf(setting: string, value: string): string {
  if (setting === 'routine' || setting === 'automation') return t.adjust.ofRoutine[value] ?? value
  if (setting === 'answer_length' && value === 'complete') return t.adjust.completeAnswers
  if (setting === 'routine_days') return value.split(',').map((day) => t.adjust.weekdays[Number(day) - 1]).join(', ')
  if (setting === 'quiet' && value.includes('-')) {
    const [from = '', to = ''] = value.split('-')
    return t.adjust.hours(hour(from), hour(to))
  }
  if (setting === 'calls_me' || setting.endsWith('_bot') || setting === 'routine_time') return value
  return t.adjust.values[value] ?? value
}

export function lookOf(setting: string): { icon: IconName; color: AgentColor } {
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

/** Where only the person changes it, and how that place is named. Absent for what is not of a screen. */
export function placeOf(setting: string): { href: string; where: string } | undefined {
  if (setting === 'mail_account') return { href: EMAIL, where: t.adjust.inPage(t.adjust.mail) }
  if (setting === 'autonomy') return { href: AGENTS, where: t.adjust.inPage(t.adjust.bots) }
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
