/** The cards of the home screen a person may hide and put in order, and how that is read. */
import type { HomeWay } from '../lib/protocol'

/** In the order they come on a wide screen and on a phone. A new card adds its line. */
export const CARDS = ['flows', 'working', 'today', 'firstSteps', 'month', 'week', 'ready', 'coming', 'canDo'] as const
export type CardKey = (typeof CARDS)[number]

/** Those that go to the column at the side where there is one. */
export const AT_THE_SIDE: readonly CardKey[] = ['firstSteps', 'month', 'week', 'ready', 'coming']

/** Where the column at the side is under the greeting, what is over comes before what goes on. */
export const standardOf = (between: boolean): readonly CardKey[] => (between ? [...AT_THE_SIDE, ...CARDS.filter((one) => !AT_THE_SIDE.includes(one))] : CARDS)

/** Every card in the order to draw, hidden or not. One that was never arranged keeps its place after its neighbour. */
export function everyCard(own: HomeWay | undefined, standard: readonly CardKey[]): CardKey[] {
  const order = (own?.order ?? []).filter((one): one is CardKey => (standard as readonly string[]).includes(one))
  if (order.length === 0) return [...standard]
  for (const [at, card] of standard.entries()) {
    if (order.includes(card)) continue
    const before = standard.slice(0, at).findLast((one) => order.includes(one))
    order.splice(before ? order.indexOf(before) + 1 : 0, 0, card)
  }
  return order
}

export const arrangedCards = (own: HomeWay | undefined, standard: readonly CardKey[]): CardKey[] =>
  everyCard(own, standard).filter((one) => !own?.hidden.includes(one))

/** What is kept of an arrangement: the order only when it is not the one that comes. */
export function keptHome(order: readonly CardKey[], hidden: ReadonlySet<CardKey>, standard: readonly CardKey[]): HomeWay {
  const same = order.every((one, at) => one === standard[at])
  return { order: same ? [] : [...order], hidden: standard.filter((one) => hidden.has(one)) }
}
