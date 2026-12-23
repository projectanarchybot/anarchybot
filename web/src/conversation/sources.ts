/** What a source says in its row, and the place where what was read lives. */
import { longDay } from '../lib/page-format'
import { t } from '../lib/page-texts'
import type { AnswerSource } from '../lib/protocol'
import { ABOUT, AGENDA, BOARD, conversationHref, HEALTH, listHref, mailHref, MONEY, pageHref, READY_LIST, taskHref } from '../lib/route'
import { dayStart } from '../things/dates'
import type { RowView } from '../things/describe'
import { lookOf, type Tone } from '../things/kinds'
import type { IconSource } from '../ui/icons'
import { more } from '../ui/moreIcons'

const LOOKS: Record<Exclude<AnswerSource['kind'], 'thing'>, { icon: IconSource; tone: Tone }> = {
  document: { icon: more.fileText, tone: 'green' },
  mail: { icon: 'mail', tone: 'blue' },
  conversation: { icon: 'messageCircle', tone: 'violet' },
  event: { icon: 'calendar', tone: 'red' },
  page: { icon: 'bookOpen', tone: 'violet' },
  note: { icon: 'sparkle', tone: 'violet' },
}

export function rowOfSource(source: AnswerSource): RowView {
  const word = source.kind === 'thing' ? (t.things.kinds as Record<string, { name: string } | undefined>)[source.itemKind ?? '']?.name : t.sources.kinds[source.kind]
  const said = [word ?? t.sources.thing, source.day && longDay(dayStart(source.day))].filter(Boolean).join(', ')
  return {
    lead: source.kind === 'thing' ? lookOf(source.itemKind ?? '') : LOOKS[source.kind],
    title: source.title,
    sub: source.gone ? `${said}. ${t.sources.gone}` : said,
  }
}

/** Where a thing of a kind is shown. */
function placeOfThing({ id, itemKind = '', list }: AnswerSource): string {
  switch (itemKind) {
    case 'task':
      return taskHref(id)
    case 'expense':
    case 'bill':
    case 'subscription':
      return MONEY
    case 'medicine':
    case 'health':
    case 'appointment':
      return HEALTH
    case 'reminder':
      return AGENDA
    case 'diary':
      return ABOUT
    case 'goal':
      return BOARD
    default:
      return listHref(list || READY_LIST + itemKind)
  }
}

/** A file opens by itself; the rest is a page of the program. One that is gone opens nothing. */
export function placeOfSource(source: AnswerSource): { file?: string; page?: string } | undefined {
  if (source.gone) return
  switch (source.kind) {
    case 'document':
      return { file: `/documents/${source.id}` }
    case 'mail':
      return { page: mailHref(source.id) }
    case 'conversation':
      return { page: conversationHref(source.id) }
    case 'event':
      return { page: AGENDA }
    case 'page':
      return { page: pageHref(source.id) }
    case 'note':
      return { page: ABOUT }
    case 'thing':
      return { page: placeOfThing(source) }
  }
}
