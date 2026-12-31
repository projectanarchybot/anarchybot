import { expect, test } from 'vitest'
import { actionFor, comboOf, opening, type Pressed } from './way'

const press = (key: string, code: string, held: Partial<Pressed> = {}): Pressed => ({ key, code, ctrlKey: false, metaKey: false, altKey: false, shiftKey: false, ...held })

// Catches a change to how the keys are read that would take away one that works today.
test('the keys as they come do what they always did', () => {
  expect(actionFor(press('k', 'KeyK', { ctrlKey: true }))).toBe('search')
  expect(actionFor(press('k', 'KeyK', { metaKey: true }))).toBe('search')
  expect(actionFor(press('n', 'KeyN'))).toBe('note')
  expect(actionFor(press('N', 'KeyN', { shiftKey: true }))).toBe('note')
  expect(actionFor(press(' ', 'Space', { ctrlKey: true, shiftKey: true }))).toBe('dictate')
  expect(actionFor(press('>', 'Period', { ctrlKey: true, shiftKey: true }))).toBe('next')
  expect(actionFor(press('<', 'Comma', { ctrlKey: true, shiftKey: true }))).toBe('previous')
  expect(actionFor(press('K', 'KeyK', { ctrlKey: true, shiftKey: true }))).toBeUndefined()
  expect(actionFor(press('n', 'KeyN', { ctrlKey: true }))).toBeUndefined()
})

test('a key the person changed is the one that works, and the old one no more', () => {
  const changed = { search: 'A-ArrowDown' }
  expect(actionFor(press('ArrowDown', 'ArrowDown', { altKey: true }), changed)).toBe('search')
  expect(actionFor(press('k', 'KeyK', { ctrlKey: true }), changed)).toBeUndefined()
})

// A letter follows what is written on the key, whatever the layout.
test('a letter is told by what the key writes and the rest by its place', () => {
  expect(comboOf(press('j', 'KeyC', { ctrlKey: true }))).toBe('C-J')
  expect(comboOf(press('!', 'Digit1', { ctrlKey: true, shiftKey: true }))).toBe('C-S-Digit1')
})

test('entering leads to the app chosen, and home when none was or it is gone', () => {
  expect(opening({ opens: 'quadro' })).toBe('#/quadro')
  expect(opening({})).toBeUndefined()
  expect(opening({ opens: 'sumiu' })).toBeUndefined()
})
