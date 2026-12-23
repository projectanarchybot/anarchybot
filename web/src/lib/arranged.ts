import type { Arrangement } from './protocol'

/** The list in the order the person gave it. What they never moved stays after, as it came. */
export function inOrder<T>(list: T[], id: (one: T) => string, order: readonly string[]): T[] {
  const rank = (one: T) => {
    const at = order.indexOf(id(one))
    return at < 0 ? order.length : at
  }
  return list.toSorted((a, b) => rank(a) - rank(b))
}

/** Whether the person turned the notices of a bot or a group off, and that is not over at `now`. */
export const isMuted = ({ muted }: Arrangement, id: string, now: number): boolean =>
  muted?.some((one) => one.id === id && (one.until === undefined || one.until > now)) ?? false

/** The folder each bot the person shelved is kept in. */
export const shelvesOf = ({ shelved }: Arrangement): Map<string, string> => new Map(shelved?.map((one) => [one.id, one.folder]))
