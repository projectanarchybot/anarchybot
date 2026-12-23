import { t } from '../lib/page-texts'
import type { Approval } from '../lib/protocol'

/** A request answered by writing is headed by what it does and where; the others have nothing here. */
export const titleOfForm = ({ kind, target, command }: Approval): string | undefined =>
  kind === 'signIn' ? t.sites.signInTo(target) : kind === 'pay' ? t.sites.payAt(command ?? '', target) : undefined
