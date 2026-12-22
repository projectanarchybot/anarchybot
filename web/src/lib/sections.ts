/**
 * The sections reached from the side on a computer and from "More" on a phone, in the order they
 * show. A new page adds its line here.
 */
import type { IconName } from '../ui/icons'
import { monthName, usd } from './format'
import type { Workspace } from './protocol'
import { MEMORY, ROUTINES, sectionOf, SETTINGS, USAGE, type Route } from './route'
import { t } from './texts'

export type Section = {
  page: Route['page']
  href: string
  icon: IconName
  tone: 'blue' | 'violet' | 'green' | 'orange'
  label: string
  /** What the list on a phone says of it. */
  note: (workspace: Workspace) => string
}

const routines: Section = { page: 'routines', href: ROUTINES, icon: 'calendarClock', tone: 'orange', label: t.routines, note: () => t.routinesNote }
const settings: Section = { page: 'settings', href: SETTINGS, icon: 'settings', tone: 'green', label: t.settings, note: () => t.settingsNote }

export const sections: readonly Section[] = [
  routines,
  {
    page: 'memory',
    href: MEMORY,
    icon: 'bookOpen',
    tone: 'violet',
    label: t.memory,
    note: ({ proposals }) => (proposals ? t.proposalsWaiting(proposals) : t.memoryNote),
  },
  {
    page: 'usage',
    href: USAGE,
    icon: 'chartColumn',
    tone: 'blue',
    label: t.usage,
    note: ({ spend }) => (spend ? t.spentIn(usd(spend.usedUsd, spend.estimated), monthName(Date.now())) : ''),
  },
  settings,
]

/** Those of the screens for daily life, where the memory is what is known of the person. */
export const simpleSections: readonly Section[] = [
  { ...routines, icon: 'repeat' },
  {
    page: 'memory',
    href: MEMORY,
    icon: 'userRound',
    tone: 'violet',
    label: t.aboutYou,
    note: ({ proposals }) => (proposals ? t.proposalsWaiting(proposals) : t.aboutYouNote),
  },
  settings,
]

/** What the person is shown, by the mode they chose. */
export const sectionsFor = (simple: boolean): readonly Section[] => (simple ? simpleSections : sections)

/** Whether a page is one of those behind "More". */
export const underMore = (page: Route['page']): boolean =>
  page === 'more' || sections.some((one) => one.page === sectionOf(page))
