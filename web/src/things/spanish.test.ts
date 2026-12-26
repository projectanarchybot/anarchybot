import { expect, it } from 'vitest'
import { understand } from './understand'

// A Wednesday.
const NOW = new Date(2026, 6, 15, 12)

it('reads a quick note written in Spanish', () => {
  expect(understand('gasté 32 en la panadería ayer', 'es', NOW)).toMatchObject({ kind: 'expense', cents: 3200, day: '2026-07-14', category: 'market' })
  expect(understand('comprar café y huevos en la lista súper', 'es', NOW)).toMatchObject({ kind: 'entry', titles: ['Café', 'Huevos'] })
  expect(understand('recuérdame llamar al banco el viernes', 'es', NOW)).toMatchObject({ kind: 'reminder', title: 'Llamar al banco', day: '2026-07-17' })
})
