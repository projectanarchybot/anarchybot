import { choosable } from './agents'
import type { Agent, Arrangement } from './protocol'

/** The list in the order the person gave it. What they never moved stays after, as it came. */
export function inOrder<T>(list: T[], id: (one: T) => string, order: readonly string[]): T[] {
  const rank = (one: T) => {
    const at = order.indexOf(id(one))
    return at < 0 ? order.length : at
  }
  return list.toSorted((a, b) => rank(a) - rank(b))
}

/** The bots the person lists, as they put them, the main one first. */
export function listedBots(agents: Agent[], { bots, hidden }: Arrangement, assistantId?: string): Agent[] {
  const listed = choosable(agents).filter((one) => !hidden?.includes(one.id))
  return inOrder(listed, (one) => one.id, bots.map((one) => one.id)).toSorted((a, b) => Number(b.id === assistantId) - Number(a.id === assistantId))
}

/** Whether the person turned the notices of a bot or a group off, and that is not over at `now`. */
export const isMuted = ({ muted }: Arrangement, id: string, now: number): boolean =>
  muted?.some((one) => one.id === id && (one.until === undefined || one.until > now)) ?? false

/** The folder each bot the person shelved is kept in. */
export const shelvesOf = ({ shelved }: Arrangement): Map<string, string> => new Map(shelved?.map((one) => [one.id, one.folder]))
