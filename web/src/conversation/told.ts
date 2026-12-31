/** How a request is said where it stands in a line: waiting with others, or already answered. */
import type { Approval } from '../lib/protocol'
import { titleOfForm } from '../sites/title'
import type { IconSource } from '../ui/icons'
import { lineOf } from './adjusted'
import { sends } from './describe'

/** What would be done, said whole: the change, what is sent, the command or the place. */
export const whatOf = (approval: Approval): string =>
  approval.change ? lineOf(approval.change) : (approval.command ?? (sends(approval) ? (approval.reason ?? approval.target) : approval.target))

export const headOf = (approval: Approval): string => titleOfForm(approval) ?? whatOf(approval)

export function iconOf(approval: Approval): IconSource {
  if (sends(approval)) return 'send'
  if (approval.kind === 'web') return 'globe'
  if (approval.kind === 'command') return 'squareTerminal'
  return approval.kind === 'pay' ? 'wallet' : 'hand'
}
