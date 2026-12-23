/** What a ready thing may do, said from what it is given and never written by hand. */
import type { ReadyWords } from './words'

export type Reach = { web?: boolean; files?: boolean; calendar?: boolean; mail?: boolean }

export type Said = {
  reach: Reach
  /** It stops for the person before going on. */
  waits?: boolean
  /** It is about money, which no bot ever spends. */
  money?: boolean
  /** It is a bot, given only its own reach. Anything else is done by one that may more. */
  bot: boolean
}

export function may({ reach, waits, money, bot }: Said, words: ReadyWords['may']): string {
  const { calendar, mail, files, web } = reach
  const parts = [
    calendar && mail ? words.calendarAndMail : (mail && words.mail) || (calendar && words.calendar),
    files && words.files,
    web && words.web,
    waits && words.waits,
    bot && money && mail && words.neverPays,
  ].filter((part) => typeof part === 'string')
  if (parts.length > 0) return parts.join('. ')
  return bot ? words.listsOnly : words.asTheBot
}
