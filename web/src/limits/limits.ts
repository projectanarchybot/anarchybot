/** What the limits of the accounts say, worked out. What is absent stays unknown: never 0% nor 100%. */
import { t } from '../lib/page-texts'
import type { AccountLimit, CliEngine, LimitWindow } from '../lib/protocol'

export type Tone = 'green' | 'orange' | 'red'

export const BARS = { green: 'var(--green)', orange: 'var(--orange)', red: 'var(--red)' }
export const INKS = { green: 'text-green-ink', orange: 'text-orange-ink', red: 'text-red-ink' }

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

/** The windows that stop everything, the shorter first. A window of a model or a bucket does not stop the rest. */
export const stopping = ({ windows }: AccountLimit): LimitWindow[] =>
  windows.filter((window) => window.name === undefined).sort((one, other) => (one.minutes ?? 0) - (other.minutes ?? 0))

export const nameOf = ({ name, included }: AccountLimit): string => (included ? t.accounts.included : name || t.accounts.mainName)

/** Charged by use: a key, of its own or of a service. */
export const isPaid = ({ engine, keyEnd, spentUsd }: AccountLimit): boolean => !engine || keyEnd !== undefined || spentUsd !== undefined

/** What is said under the name of an account: how it pays, or what it is on. */
export function underOf(account: AccountLimit): string {
  if (account.included) return t.accounts.includedNote
  if (account.keyEnd !== undefined) return t.services.keyEnding(account.keyEnd)
  if (isPaid(account)) return t.accounts.noKey
  if (account.state === 'signedOut') return t.accounts.noLogin
  return account.plan ? t.limits.plan(account.plan) : t.limits.noPlan
}

export type Lines = {
  /** The one in use of each engine. */
  now: AccountLimit[]
  /** Those that wait their turn, in the order of the person. */
  then: AccountLimit[]
  /** Those at a limit, which come back by themselves. */
  resting: AccountLimit[]
  /** The services of models, paid by use. */
  services: AccountLimit[]
}

export function linesOf(accounts: AccountLimit[]): Lines {
  const lines: Lines = { now: [], then: [], resting: [], services: [] }
  for (const account of accounts) {
    if (!account.engine) lines.services.push(account)
    else if (account.inUse) lines.now.push(account)
    else lines[account.state === 'limited' ? 'resting' : 'then'].push(account)
  }
  return lines
}

/** The next of the order that can answer for an engine, which the person may put in use. */
export const nextOf = (accounts: AccountLimit[], engine: CliEngine): AccountLimit | undefined =>
  linesOf(accounts).then.find((one) => one.engine === engine && one.state !== 'signedOut' && !one.included)

/** How little is left of the account an engine is using. */
export type Ring = { engine: CliEngine; left: number; tone: Tone; account: AccountLimit }

/** One per engine whose account in use has something known. */
export function ringsOf(accounts: AccountLimit[]): Ring[] {
  return linesOf(accounts).now.flatMap((account): Ring[] => {
    const engine = account.engine!
    if (account.state === 'limited') return [{ engine, left: 0, tone: 'red', account }]
    const known = stopping(account).flatMap((window) => {
      const left = leftOf(window)
      return left === undefined ? [] : [{ engine, left, tone: toneOf(window), account }]
    })
    return known.sort((one, other) => one.left - other.left).slice(0, 1)
  })
}
