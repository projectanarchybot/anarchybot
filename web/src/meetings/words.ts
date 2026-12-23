/** How the meetings say days and whose a thing is. */
import { daysBetween } from '../lib/format'
import { shortDay, weekdayName } from '../lib/page-format'
import { t } from '../lib/page-texts'
import { dayStart } from '../things/dates'

/** A day due, as said after a name: "hoje", "quarta", or the date when far. `day` is `YYYY-MM-DD`. */
export function dueDay(day: string, now: number): string {
  const at = dayStart(day)
  const ahead = -daysBetween(at, now)
  if (ahead === 0) return t.today
  if (ahead === 1) return t.tomorrow
  if (ahead === -1) return t.yesterday
  return ahead > 1 && ahead < 7 ? weekdayName(at).toLocaleLowerCase(t.language) : shortDay(at)
}
