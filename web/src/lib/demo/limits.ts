/** How the made-up accounts stand with their limits: what the drawing shows. */
import type { AccountInfo, AccountLimit, LimitWindow, Settings } from '../protocol'
import { at, DAY } from './data'

const HOUR = 60 * 60_000

/** A window of `hours` seen now. One that has not started counting has no time to renew. */
function used(hours: number, usedPercent: number, resetsAt?: number, runsOutAt?: number): LimitWindow {
  return { minutes: hours * 60, usedPercent, resetsAt, runsOutAt, seenAt: Date.now() }
}

type Drawn = Pick<AccountLimit, 'name' | 'plan' | 'windows'> & { limitedUntil?: number }

/** The accounts of the drawing, by id. The days to come are as far as its hours of a Tuesday put them. */
function drawn(): Record<string, Drawn | undefined> {
  const back = at(16, 40)
  return {
    claude: {
      name: 'Pessoal',
      plan: 'max',
      windows: [used(5, 20, at(17, 10)), used(7 * 24, 75, at(20, 55) + 4 * DAY, Date.now() + DAY)],
    },
    trabalho: { name: 'Trabalho', plan: 'pro', windows: [used(5, 0), used(7 * 24, 12, at(9, 0) + 6 * DAY)] },
    codex: {
      name: 'Pessoal',
      plan: 'plus',
      windows: [used(5, 100, back), used(7 * 24, 58, at(8, 0) + 3 * DAY)],
      limitedUntil: Math.max(back, Date.now() + HOUR),
    },
  }
}

function account({ id, engine, name, chosen, account }: AccountInfo): AccountLimit {
  const base = { id, engine, name, inUse: chosen ?? false }
  const known = drawn()[id]
  if (!account) return { ...base, state: 'signedOut', windows: [] }
  if (!known) return { ...base, state: 'unknown', windows: [] }
  const { limitedUntil, ...shown } = known
  if (limitedUntil !== undefined) return { ...base, ...shown, state: 'limited', until: limitedUntil }
  return { ...base, ...shown, state: 'fine' }
}

/** The service of the drawing stands for those the person added. */
const service: AccountLimit = {
  id: 'gemini',
  name: 'Gemini',
  address: 'https://generativelanguage.googleapis.com/v1beta/openai',
  keyEnd: '4f2a',
  inUse: true,
  state: 'fine',
  windows: [],
  spentUsd: 4.1,
}

export function limitsOf({ accounts, providers }: Settings): AccountLimit[] {
  return [...accounts.map(account), ...(providers.length > 0 ? [service] : [])]
}
