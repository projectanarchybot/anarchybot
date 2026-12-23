import { expect, test } from 'vitest'
import { inBar } from './apps'

const keys = (advanced: boolean, chosen?: string[]) => inBar(advanced, chosen).map((one) => one.key)

test('the bar starts with the apps of the mode on screen', () => {
  // Agenda is chosen from the start, and the bar draws it only once a calendar is linked.
  expect(keys(false)).toEqual(['inicio', 'conversas', 'quadro', 'rotinas', 'automacoes', 'fluxos', 'agenda', 'apps'])
  expect(keys(true)).toEqual(['inicio', 'conversas', 'quadro', 'rotinas', 'automacoes', 'fluxos', 'agenda', 'agentes', 'uso', 'apps'])
})

test('the person chooses what stays, and the fixed ones stay anyway', () => {
  expect(keys(false, ['sobre'])).toEqual(['inicio', 'conversas', 'sobre', 'apps'])
  // One of the advanced mode that was chosen is not offered without it.
  expect(keys(false, ['skills'])).toEqual(['inicio', 'conversas', 'apps'])
})
