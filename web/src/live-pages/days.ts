/** A day of what comes, as it is read and by how near it is. */
import { daysBetween } from '../lib/format'
import { roughNow } from '../lib/clock.svelte'

export function dayTone(day: string, language: string, now = roughNow()): { label: string; tone: string } {
  const [year = 0, month = 1, date = 1] = day.split('-').map(Number)
  const at = new Date(year, month - 1, date)
  const weekday = new Intl.DateTimeFormat(language, { weekday: 'short' }).format(at).replace('.', '')
  const away = daysBetween(now, at.getTime())
  const tone = away <= 1 ? 'bg-red-soft text-red-ink' : away <= 3 ? 'bg-orange-soft text-orange-ink' : 'bg-field'
  return { label: `${weekday.charAt(0).toUpperCase()}${weekday.slice(1)} ${date}`, tone }
}
