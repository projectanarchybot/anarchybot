// What a line of the list says of its file.
import type { App } from '../lib/app.svelte'
import { daysBetween, timeOfDay } from '../lib/format'
import { dayOf, shortDay, weekdayName } from '../lib/page-format'
import { t } from '../lib/page-texts'
import type { FileEntry, Workspace } from '../lib/protocol'
import { namesOf } from '../things/me'
import type { IconName } from '../ui/icons'
import { more } from '../ui/moreIcons'

export type FileSort = 'sheet' | 'text' | 'slides' | 'board' | 'pdf' | 'picture' | 'other'

const SHEETS = /\.(xlsx|xlsm|csv|tsv)$/i
const TEXTS = /\.(txt|md|markdown|json|log|xml|yaml|yml|toml|ini)$/i

export function sortOf({ name, kind, extension }: Pick<FileEntry, 'name' | 'kind' | 'extension'>): FileSort {
  if (kind === 'image') return 'picture'
  if (SHEETS.test(name)) return 'sheet'
  if (extension === 'pdf') return 'pdf'
  // Ours, told by their ending: both are plain text underneath.
  if (extension === 'slides' || extension === 'board') return extension
  return TEXTS.test(name) ? 'text' : 'other'
}

export const ICONS = {
  sheet: { icon: more.fileText, tone: 'green' },
  text: { icon: more.fileText, tone: 'blue' },
  slides: { icon: more.monitor, tone: 'violet' },
  board: { icon: 'pencil' satisfies IconName, tone: 'yellow' },
  pdf: { icon: more.fileText, tone: 'red' },
  picture: { icon: 'image' satisfies IconName, tone: 'orange' },
  other: { icon: more.fileText, tone: 'field' },
} as const

/** The name without its ending, which the icon and the line under it already tell. */
export const titleOf = (name: string): string => name.replace(/(?<=.)\.[a-z0-9]{1,8}$/i, '')

/** The name of a person, "você" for who looks, or of a bot. */
export function authorName(app: App, workspace: Workspace, person?: string, agent?: string): string {
  if (agent) return app.agent(agent)?.name ?? t.shelf.someone
  if (person === undefined || namesOf(app).mine(person)) return t.shelf.you
  return workspace.people?.find((one) => one.id === person)?.name ?? t.shelf.someone
}

/** "hoje", "ontem", the day of the week within one, or the date. */
export function dayWord(at: number, now: number): string {
  const days = daysBetween(at, now)
  if (days < 2) return dayOf(at, now)
  return days < 7 ? weekdayName(at).toLocaleLowerCase(t.language) : shortDay(at)
}

export function lineOf(app: App, workspace: Workspace, file: FileEntry, now: number): string {
  const sort = sortOf(file)
  const kind = t.shelf[sort]
  if (sort === 'picture' && file.made && file.agentId) return `${kind}, ${t.shelf.madeBy(authorName(app, workspace, undefined, file.agentId))}`
  const { person, agent } = file.changedBy ?? {}
  const together = person !== undefined && agent !== undefined
  const authors = together ? [t.shelf.both(authorName(app, workspace, person), authorName(app, workspace, undefined, agent))] : []
  const day = dayWord(file.at, now)
  const when = !together && daysBetween(file.at, now) === 0 ? `${day}, ${timeOfDay(file.at)}` : day
  return [kind, ...(file.pages ? [t.shelf.pages(file.pages)] : []), ...authors, when].join(', ')
}

/** Where its bytes are served. */
export const addressOf = (file: Pick<FileEntry, 'id' | 'conversationId'>): string =>
  `${file.conversationId ? '/files' : '/documents'}/${encodeURIComponent(file.id)}`

/** A picture at the size of this screen, which the server makes: the whole one is only for looking near. */
export const screenAddressOf = (file: Pick<FileEntry, 'id' | 'conversationId'>): string =>
  `${addressOf(file)}?side=${Math.ceil(Math.max(innerWidth, innerHeight) * devicePixelRatio)}`
