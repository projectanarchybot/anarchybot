/** How the made-up accounts stand with their limits. */
import type { AccountInfo, AccountLimit, LimitWindow, Settings } from '../protocol'

const HOUR = 60 * 60_000

/** A window of `hours` that renews `left` hours from `now`. */
function used(now: number, hours: number, usedPercent: number, left: number): LimitWindow {
  return { minutes: hours * 60, usedPercent, resetsAt: now + left * HOUR, seenAt: now }
}

function account({ id, engine, name, chosen, account, keyEnd }: AccountInfo, now: number): AccountLimit {
  const base = { id, engine, name, inUse: chosen ?? false }
  if (account === 'key') return { ...base, state: 'fine', windows: [], keyEnd, spentUsd: 4.1 }
  if (!account) return { ...base, state: 'signedOut', windows: [] }
  const windows = [used(now, 5, 20, 3), used(now, 7 * 24, 75, 4 * 24)]
  return { ...base, state: 'fine', plan: engine === 'claude' ? 'max' : 'plus', windows }
}

export function limitsOf({ accounts, providers }: Settings, now: number): AccountLimit[] {
  const services = providers.map(({ id, name, keyEnd }): AccountLimit => ({ id, name, keyEnd, inUse: false, state: 'fine', windows: [] }))
  return [...accounts.map((one) => account(one, now)), ...services]
}
