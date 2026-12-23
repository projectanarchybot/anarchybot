import type { Stage } from '../lib/protocol'

/** The colour that marks each column. */
export const STAGE_DOTS: Record<Stage, string> = { todo: 'bg-outline', doing: 'bg-green', waiting: 'bg-orange', done: 'bg-blue' }

/** The counter of a column, on a phone, while its column is on screen. */
export const STAGE_CHOSEN: Record<Stage, string> = {
  todo: 'border-[1.5px] border-outline bg-field',
  doing: 'border-[1.5px] border-green bg-green-soft text-green-ink',
  waiting: 'border-[1.5px] border-orange bg-orange-soft text-orange-ink',
  done: 'border-[1.5px] border-blue bg-blue-soft text-blue-ink',
}
