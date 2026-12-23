import { t } from '../lib/page-texts'
import type { Approval } from '../lib/protocol'

/**
 * A request answered in a form of its own is headed by what it does and where; the others have
 * nothing here.
 */
export const titleOfForm = ({ kind, target, command, reason }: Approval): string | undefined => {
  if (kind === 'signIn') return t.sites.signInTo(target)
  if (kind === 'pay') return t.sites.payAt(command ?? '', target)
  return kind === 'confirm' ? (reason ?? t.confirm.title(target)) : undefined
}
