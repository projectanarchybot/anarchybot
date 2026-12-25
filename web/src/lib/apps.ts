/**
 * Every app the program has, once: the bar, the tabs of a phone, the page of apps and the headers
 * read from here. A new page adds its line.
 */
import type { IconName } from '../ui/icons'
import type { AgentColor } from './protocol'
import { ABOUT, AGENDA, APPS, AGENTS, AUTOMATIONS, BOARD, CHATS, EMAIL, FILES, FLOWS, HEALTH, LISTS, MEMORY, MONEY, PAGES, panelHref, ROUTINES, settingsHref, SKILLS, USAGE, READY, type Route } from './route'

export type AppKey =
  | 'inicio'
  | 'conversas'
  | 'quadro'
  | 'automacoes'
  | 'rotinas'
  | 'fluxos'
  | 'agenda'
  | 'email'
  | 'dinheiro'
  | 'listas'
  | 'arquivos'
  | 'saude'
  | 'paginas'
  | 'prontos'
  | 'apps'
  | 'sobre'
  | 'memoria'
  | 'agentes'
  | 'skills'
  | 'uso'
  | 'conectores'
  | 'terminal'
  | 'previa'

export type AppEntry = {
  key: AppKey
  icon: IconName
  color: AgentColor | 'red'
  /** `fixed` stays in the bar; the others are chosen on the page of apps. */
  group: 'fixed' | 'work' | 'life' | 'more'
  href: string
  /** The pages that mark it in the bar. */
  pages: Route['page'][]
  /** Only exists with the advanced mode on. */
  advanced?: true
  /** In the bar before the person chooses anything. */
  starts?: true
  /** Shows in the bar only once this is linked. */
  needs?: 'calendar' | 'mail'
}

export const apps: readonly AppEntry[] = [
  { key: 'inicio', icon: 'house', color: 'blue', group: 'fixed', href: '#/', pages: ['home'] },
  { key: 'conversas', icon: 'messageCircle', color: 'green', group: 'fixed', href: CHATS, pages: ['chats', 'conversation', 'call', 'meeting', 'browser', 'folder', 'team'] },
  { key: 'quadro', icon: 'squareKanban', color: 'violet', group: 'work', href: BOARD, pages: ['board', 'performance'], starts: true },
  { key: 'rotinas', icon: 'alarmClock', color: 'blue', group: 'work', href: ROUTINES, pages: ['routines'], starts: true },
  { key: 'automacoes', icon: 'zap', color: 'orange', group: 'work', href: AUTOMATIONS, pages: ['automations'], starts: true },
  { key: 'fluxos', icon: 'waypoints', color: 'pink', group: 'work', href: FLOWS, pages: ['flows'], starts: true },
  { key: 'prontos', icon: 'shoppingBasket', color: 'green', group: 'work', href: READY, pages: ['prontos'] },
  { key: 'agenda', icon: 'calendar', color: 'red', group: 'life', href: AGENDA, pages: ['agenda'], starts: true, needs: 'calendar' },
  { key: 'email', icon: 'mail', color: 'blue', group: 'life', href: EMAIL, pages: ['email'], needs: 'mail' },
  { key: 'dinheiro', icon: 'wallet', color: 'green', group: 'life', href: MONEY, pages: ['money'] },
  { key: 'listas', icon: 'listChecks', color: 'yellow', group: 'life', href: LISTS, pages: ['lists'] },
  { key: 'arquivos', icon: 'folder', color: 'blue', group: 'life', href: FILES, pages: ['files'] },
  { key: 'saude', icon: 'heartPulse', color: 'red', group: 'life', href: HEALTH, pages: ['health'] },
  { key: 'paginas', icon: 'appWindow', color: 'orange', group: 'life', href: PAGES, pages: ['paginas'] },
  { key: 'sobre', icon: 'bookHeart', color: 'pink', group: 'life', href: ABOUT, pages: ['about'] },
  { key: 'agentes', icon: 'users', color: 'violet', group: 'more', href: AGENTS, pages: ['agents'], advanced: true, starts: true },
  { key: 'uso', icon: 'chartColumn', color: 'blue', group: 'more', href: USAGE, pages: ['usage', 'limits'], advanced: true, starts: true },
  { key: 'memoria', icon: 'bookOpen', color: 'violet', group: 'more', href: MEMORY, pages: ['memory'], advanced: true },
  { key: 'skills', icon: 'sparkle', color: 'violet', group: 'more', href: SKILLS, pages: ['skills'], advanced: true },
  { key: 'conectores', icon: 'plug', color: 'green', group: 'more', href: settingsHref('conectores'), pages: [], advanced: true },
  { key: 'terminal', icon: 'squareTerminal', color: 'orange', group: 'more', href: panelHref('terminal'), pages: [], advanced: true },
  { key: 'previa', icon: 'appWindow', color: 'blue', group: 'more', href: panelHref('preview'), pages: [], advanced: true },
  { key: 'apps', icon: 'layoutGrid', color: 'violet', group: 'fixed', href: APPS, pages: ['apps'] },
]

/** The apps there are with the mode on screen. */
export const appsFor = (advanced: boolean): AppEntry[] => apps.filter((one) => advanced || !one.advanced)

/**
 * Which apps the bar holds. `chosen` is absent before the person chose. One with `conversas` in
 * it is in the order the person gave, between home and the page of apps; one without it is of
 * before there was an order, and keeps the order of the table.
 */
export function inBar(advanced: boolean, chosen?: readonly string[]): AppEntry[] {
  const held = appsFor(advanced).filter((one) => one.group === 'fixed' || (chosen ? chosen.includes(one.key) : one.starts))
  if (!chosen?.includes('conversas')) return held
  const rank = ({ key }: AppEntry) => (key === 'inicio' ? -1 : key === 'apps' ? chosen.length : chosen.indexOf(key))
  return held.toSorted((a, b) => rank(a) - rank(b))
}

/** The apps in view for a person: what needs something linked is there only once it is. */
export const shownApps = (advanced: boolean, chosen: readonly string[] | undefined, linked: Record<'calendar' | 'mail', boolean>): AppEntry[] =>
  inBar(advanced, chosen).filter((one) => !one.needs || linked[one.needs])

/** The apps of the menu that can be moved, whether or not they are in view now. */
export const menuOf = (chosen?: readonly string[]): AppKey[] =>
  inBar(true, chosen).flatMap(({ key }) => (key === 'inicio' || key === 'apps' ? [] : [key]))

export const appOfPage = (page: Route['page']): AppEntry | undefined => apps.find((one) => one.pages.includes(page))

/** Which of the apps in view a page marks: one that is not among them is reached from the page of apps. */
export function marked(page: Route['page'], inView: readonly AppKey[]): AppKey | undefined {
  const key = appOfPage(page)?.key
  return key === undefined || inView.includes(key) ? key : 'apps'
}

export const appOf = (key: AppKey): AppEntry => apps.find((one) => one.key === key)!
