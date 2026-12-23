import { daysBetween } from '../lib/format'
import { longDay, priceOf } from '../lib/page-format'
import { t } from '../lib/page-texts'
import type { Routine } from '../lib/protocol'
import { briefWhen } from './words'

/** How a watch stands, in the line under its name. */
export function watchNote({ watch, state, when }: Routine, now: number): string {
  const looked = state?.looked
  const trouble = state?.trouble && t.watches.troubles[state.trouble]
  if (watch?.kind === 'news') return watch.detail ?? briefWhen(when)
  if (watch?.kind === 'page') {
    const standing = state?.changed && daysBetween(state.changed, now) === 0 ? t.watches.changedToday : t.watches.unchanged
    return `${watch.detail ?? t.watches.page}. ${trouble ?? (looked ? standing : t.watches.notYet)}`
  }
  const price = state?.price && priceOf(state.price)
  const seen = price && looked && (daysBetween(looked, now) === 0 ? t.watches.today(price) : t.watches.on(price, longDay(looked)))
  const limit = watch?.below && t.watches.below(priceOf(watch.below))
  return [trouble ?? (seen || t.watches.notYet), limit].filter(Boolean).join('. ')
}
