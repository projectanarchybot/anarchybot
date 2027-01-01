import { t } from '../lib/page-texts'
import type { Picked } from '../lib/protocol'
import type { IconName } from '../ui/icons'

/** The calendar and the e-mail are said in the words of this screen; the rest by their own names. */
export function useName({ kind, id, name = id }: Picked): string {
  if (kind === 'app' && id === 'calendar') return t.inside.calendar
  return kind === 'app' && id === 'mail' ? t.inside.mail : name
}

export const useIcon = ({ kind }: Picked) => (kind === 'skill' ? 'sparkle' : kind === 'app' ? 'plug' : 'messageCircle') satisfies IconName

export const sameUse = (one: Picked, other: Picked): boolean => one.kind === other.kind && one.id === other.id
