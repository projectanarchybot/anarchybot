/** What the menu of the week asks for and nobody has, counted from the things alone. */
import { dateOf } from '../lib/page-format'
import type { Item } from '../lib/protocol'
import { addDays } from './dates'
import { capitalized, quantityOf } from './understand'

const DAYS = 7

const named = (written: string): string => quantityOf(written.trim()).title.toLocaleLowerCase()

/**
 * The ingredients of the meals of the week, each once, that the list of shopping neither holds nor
 * had marked. A meal without a day counts.
 */
export function missingFor(meals: Item[], list: Item[], now: number): string[] {
  const [first, last] = [dateOf(now), dateOf(addDays(now, DAYS - 1))]
  const had = new Set(list.map((one) => named(one.title)))
  const found = new Map<string, string>()
  for (const meal of meals) {
    if (meal.day !== undefined && (meal.day < first || meal.day > last)) continue
    for (const written of (meal.data.ingredients as string[] | undefined) ?? []) {
      const name = named(written)
      if (name !== '' && !had.has(name)) found.set(name, capitalized(name))
    }
  }
  return [...found.values()]
}
