/** The list in the order the person gave it. What they never moved stays after, as it came. */
export function inOrder<T>(list: T[], id: (one: T) => string, order: readonly string[]): T[] {
  const rank = (one: T) => {
    const at = order.indexOf(id(one))
    return at < 0 ? order.length : at
  }
  return list.toSorted((a, b) => rank(a) - rank(b))
}
