import { daysBetween, timeOfDay } from '../lib/format'
import type { AgentColor } from '../lib/protocol'
import { shortDay } from '../lib/page-format'
import { t } from '../lib/page-texts'
import { icons, type IconName, type IconSource } from '../ui/icons'
import { more } from '../ui/moreIcons'

/** A number of a chart, with its unit where each language puts a sign of money, or else after it. */
export function withUnit(value: number, unit = ''): string {
  const amount = new Intl.NumberFormat(t.language, { maximumFractionDigits: 2 }).format(value)
  if (unit === '') return amount
  return /[$€£]$/.test(unit) ? `${unit} ${amount}` : `${amount} ${unit}`
}

/** When a page was changed, as told within a line. */
export function changedWhen(at: number, now: number): string {
  const days = daysBetween(at, now)
  if (days === 0) return `${t.today}, ${timeOfDay(at)}`
  return days === 1 ? t.yesterday : shortDay(at)
}

/** The drawing of a page, among those a page may have. */
export const drawingOf = (name = ''): IconSource =>
  name in icons ? (name as IconName) : ((more as Record<string, IconSource>)[name] ?? more.fileText)

/** The colour of each drawing, so that a page is told apart by what it is about. */
const COLOURS: Record<string, AgentColor | 'red'> = {
  wallet: 'green',
  bookOpen: 'violet',
  pill: 'orange',
  heartPulse: 'red',
  calendar: 'red',
  utensils: 'orange',
  gift: 'pink',
  shoppingCart: 'yellow',
}

export const colourOf = (name = ''): AgentColor | 'red' => COLOURS[name] ?? 'blue'

/** The color of what is said beside a number. */
export function noteInk(tone: 'good' | 'attention' | 'urgent' | undefined): string {
  if (tone === 'urgent') return 'text-red-ink'
  return tone === 'good' ? 'text-green-ink' : tone === 'attention' ? 'text-orange-ink' : 'text-muted'
}
