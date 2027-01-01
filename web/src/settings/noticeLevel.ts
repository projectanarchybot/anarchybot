/** One level of notices for every channel at once, read from what each channel is told. */
import type { NoticeKinds, Notices, NoticeWay } from '../lib/protocol'

export type Level = 'all' | 'mine' | 'none'

const KINDS: Record<Level, NoticeKinds> = {
  all: { requests: true, answers: true, routines: true, limit: true, reminders: true },
  mine: { requests: true, answers: false, routines: false, limit: false, reminders: true },
  none: { requests: false, answers: false, routines: false, limit: false, reminders: false },
}

export const LEVELS = Object.keys(KINDS) as Level[]

const WAYS: NoticeWay[] = ['push', 'telegram', 'whatsapp', 'slack', 'discord']

/** The channels there are: the browsers, and each chat that is connected. */
const connected = (notices: Notices): NoticeWay[] => {
  const chats = { push: true, telegram: notices.bot, whatsapp: notices.number, slack: notices.slackBot, discord: notices.discordBot }
  return WAYS.filter((way) => chats[way])
}

const same = (one: NoticeKinds, other: NoticeKinds) => (Object.keys(one) as (keyof NoticeKinds)[]).every((kind) => one[kind] === other[kind])

/** `custom` where the channels differ, or are told something none of the levels is. */
export const levelOf = (notices: Notices): Level | 'custom' => LEVELS.find((level) => connected(notices).every((way) => same(notices[way], KINDS[level]))) ?? 'custom'

/** What to keep for each channel when a level is chosen, so that one connected later follows it too. */
export const choicesFor = (level: Level) => WAYS.map((way) => ({ way, kinds: KINDS[level] }))
