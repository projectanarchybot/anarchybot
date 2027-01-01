import { expect, test } from 'vitest'
import { arrangedCards, CARDS, keptHome } from './cards'

const standard = [...CARDS]

test('nothing arranged is the home screen as it comes', () => {
  expect(arrangedCards(undefined, standard)).toEqual(standard)
  expect(arrangedCards({ order: [], hidden: [] }, standard)).toEqual(standard)
})

test('the cards go in the order given, without the hidden ones', () => {
  const own = { order: ['ready', 'today', ...standard.filter((one) => one !== 'ready' && one !== 'today')], hidden: ['week'] }
  const shown = arrangedCards(own, standard)
  expect(shown.slice(0, 2)).toEqual(['ready', 'today'])
  expect(shown).not.toContain('week')
})

// Catches a card of a newer version that a saved arrangement would leave out, or send to the end.
test('a card the arrangement never heard of shows at its own place', () => {
  const older = { order: standard.filter((one) => one !== 'month').toReversed(), hidden: [] }
  const shown = arrangedCards(older, standard)
  expect(shown[shown.indexOf('month') - 1]).toBe('firstSteps')
  expect(arrangedCards({ order: ['gone'], hidden: [] }, standard)).toEqual(standard)
})

// Catches an arrangement that only hid something from fixing the order of one width on all of them.
test('the order is kept only when it differs', () => {
  expect(keptHome(standard, new Set(['week']), standard)).toEqual({ order: [], hidden: ['week'] })
  const moved = [standard[1]!, standard[0]!, ...standard.slice(2)]
  expect(keptHome(moved, new Set(), standard).order).toEqual(moved)
})
