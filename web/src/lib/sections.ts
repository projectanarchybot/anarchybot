/**
 * The sections reached from the side on a computer and from "More" on a phone, in the order they
 * show. A new page adds its line here.
 */
import type { IconName } from '../ui/icons'
import { monthName, usd } from './format'
import type { Workspace } from './protocol'
import { MEMORY, ROUTINES, SETTINGS, USAGE, type Route } from './route'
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

export const sections: readonly Section[] = [
  { page: 'routines', href: ROUTINES, icon: 'calendarClock', tone: 'orange', label: t.routines.title, note: () => t.routines.subtitle },
  {
    page: 'memory',
    href: MEMORY,
    icon: 'bookOpen',
    tone: 'violet',
    label: t.memory.title,
    note: ({ proposals }) => (proposals ? t.memory.waiting(proposals) : t.memory.note),
  },
  {
    page: 'usage',
    href: USAGE,
    icon: 'chartColumn',
    tone: 'blue',
    label: t.usage,
    note: ({ spend }) => (spend ? t.usagePage.spentIn(usd(spend.usedUsd, spend.estimated), monthName(Date.now())) : ''),
  },
  { page: 'settings', href: SETTINGS, icon: 'settings', tone: 'green', label: t.settings, note: () => t.settingsPage.note },
]

/** Whether a page is one of those behind "More". */
export const underMore = (page: Route['page']): boolean => page === 'more' || sections.some((one) => one.page === page)
