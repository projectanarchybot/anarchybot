/** How the meetings say days and whose a thing is. */
import { daysBetween } from '../lib/format'
import { shortDay, weekdayName } from '../lib/page-format'
import { t } from '../lib/page-texts'
import type { Meeting } from '../lib/protocol'
import { dayStart } from '../things/dates'

/** Where a meeting stands: "Estoque, 2 de 4", or its title between topics. */
export function placeOf(meeting: Meeting): string {
  const at = meeting.topics.findIndex((topic) => topic.state === 'now')
  return at < 0 ? meeting.title : t.meetings.place(meeting.topics[at]!.title, at + 1, meeting.topics.length)
}

/** The minutes of the agenda that are still to come. */
export const minutesLeft = (meeting: Meeting): number => meeting.topics.filter((topic) => topic.state !== 'done').reduce((sum, topic) => sum + topic.minutes, 0)

/** A day due, as said after a name: "hoje", "quarta", or the date when far. `day` is `YYYY-MM-DD`. */
export function dueDay(day: string, now: number): string {
  const at = dayStart(day)
  const ahead = -daysBetween(at, now)
  if (ahead === 0) return t.today
  if (ahead === 1) return t.tomorrow
  if (ahead === -1) return t.yesterday
  return ahead > 1 && ahead < 7 ? weekdayName(at).toLocaleLowerCase(t.language) : shortDay(at)
}
