/** What the limits of the accounts say, worked out. What is absent stays unknown: never 0% nor 100%. */
import type { AccountLimit, CliEngine, LimitWindow } from '../lib/protocol'

export type Tone = 'green' | 'orange' | 'red'

const MINUTE_MS = 60_000

/** The whole percent still to use. */
export const leftOf = ({ usedPercent }: LimitWindow): number | undefined =>
  usedPercent === undefined ? undefined : Math.max(0, Math.round(100 - usedPercent))

export function toneOf(window: LimitWindow): Tone {
  if (leftOf(window) === 0) return 'red'
  return window.runsOutAt === undefined ? 'green' : 'orange'
}

/** The part of the window, from 0 to 1, that is still to go before it renews. */
export function timeLeft({ resetsAt, minutes }: LimitWindow, now: number): number | undefined {
  if (resetsAt === undefined || !minutes) return
  return Math.min(1, Math.max(0, (resetsAt - now) / (minutes * MINUTE_MS)))
}

/** How little is left of the account an engine is using. */
export type Ring = { engine: CliEngine; left: number; tone: Tone }

/** One per engine whose account in use has something known. A window of a model or a bucket does not stop the rest. */
export function ringsOf(accounts: AccountLimit[]): Ring[] {
  return accounts.flatMap(({ engine, inUse, state, windows }): Ring[] => {
    if (!engine || !inUse) return []
    if (state === 'limited') return [{ engine, left: 0, tone: 'red' }]
    const known = windows.flatMap((window) => {
      const left = window.name === undefined ? leftOf(window) : undefined
      return left === undefined ? [] : [{ engine, left, tone: toneOf(window) }]
    })
    return known.sort((one, other) => one.left - other.left).slice(0, 1)
  })
}
