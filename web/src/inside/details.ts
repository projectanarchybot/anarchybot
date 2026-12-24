import type { AgentColor } from '../lib/protocol'
import type { IconSource } from '../ui/icons'

/** One line of the details: what it is, how it stands and where it leads. */
export type Line = {
  icon: IconSource
  tone: AgentColor | 'red'
  name: string
  value?: string
  href?: string
  onclick?: () => void
}
export type Group = { title: string; lines: Line[] }
