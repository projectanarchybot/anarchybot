import { startOfDay } from '../lib/format'
import type { SearchFilters } from '../lib/protocol'
import { SEARCH_MARK } from '../lib/route'

/** How far back each period goes, in days before today. */
export const PERIODS = { day: 0, week: 6, month: 29 }
export const KINDS = ['image', 'document', 'link'] as const

/** The filters as the address keeps them: a period stands for itself, to be counted from the day it is read. */
export type Narrowing = { who?: string; when?: keyof typeof PERIODS; kind?: (typeof KINDS)[number]; favourites?: true; files?: true }

export const narrows = (narrowing: Narrowing): boolean => Object.values(narrowing).some(Boolean)

export function toSearch({ when, ...rest }: Narrowing): SearchFilters {
  if (!when) return rest
  const since = new Date(startOfDay(Date.now()))
  return { ...rest, since: since.setDate(since.getDate() - PERIODS[when]) }
}

export function readFilters(hash: string): Narrowing {
  const at = hash.indexOf(SEARCH_MARK)
  const kept = new URLSearchParams(at < 0 ? '' : hash.slice(at + SEARCH_MARK.length))
  const [who, when, kind] = [kept.get('who'), kept.get('when'), kept.get('kind')]
  return {
    ...(who && { who }),
    ...(when && Object.hasOwn(PERIODS, when) && { when: when as keyof typeof PERIODS }),
    ...(KINDS.includes(kind as never) && { kind: kind as (typeof KINDS)[number] }),
    ...(kept.has('favourites') && { favourites: true as const }),
    ...(kept.has('files') && { files: true as const }),
  }
}

/** Writes them at the end of the address, without a step to go back to. */
export function keepFilters(narrowing: Narrowing): void {
  const [page = ''] = location.hash.split(SEARCH_MARK)
  const said = new URLSearchParams(Object.entries(narrowing).flatMap(([key, value]) => (value ? [[key, String(value)]] : [])))
  const hash = said.size > 0 ? `${page || '#/'}${SEARCH_MARK}${said}` : page
  if (hash !== location.hash) history.replaceState(history.state, '', hash || location.pathname + location.search)
}
