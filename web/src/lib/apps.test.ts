import { expect, test } from 'vitest'
import { inBar, marked } from './apps'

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

test('an app that is not in view marks the page of apps, where it is reached from', () => {
  const inView = inBar(false).map((one) => one.key)
  expect(marked('routines', inView)).toBe('rotinas')
  expect(marked('money', inView)).toBe('apps')
  expect(marked('settings', inView)).toBeUndefined()
})

test('the menu keeps the order the person gave, between home and the page of apps', () => {
  expect(keys(false, ['agenda', 'conversas', 'quadro'])).toEqual(['inicio', 'agenda', 'conversas', 'quadro', 'apps'])
})
