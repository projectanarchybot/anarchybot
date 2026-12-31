import { expect, test } from 'vitest'
import { capsOf, refusalOf } from './keymap'

// Each would leave the person with a key that does nothing, or that breaks the page.
test('keys the browser keeps and keys the screen needs are refused with their reason', () => {
  expect(refusalOf('search', 'C-N')).toEqual({ why: 'browser' })
  expect(refusalOf('search', 'C-S-T')).toEqual({ why: 'browser' })
  expect(refusalOf('note', 'Tab')).toEqual({ why: 'screen' })
  expect(refusalOf('note', 'C-C')).toEqual({ why: 'screen' })
  expect(refusalOf('note', 'ArrowDown')).toEqual({ why: 'screen' })
})

test('a clash names the other key, changed or not', () => {
  expect(refusalOf('note', 'C-K')).toEqual({ why: 'clash', with: 'search' })
  expect(refusalOf('search', 'M')).toEqual({ why: 'clash', with: 'mute' })
  expect(refusalOf('search', 'A-J', { note: 'A-J' })).toEqual({ why: 'clash', with: 'note' })
  // The one a changed key left is free.
  expect(refusalOf('note', 'C-K', { search: 'C-J' })).toBeUndefined()
})

test('a key pressed for what already has it is fine', () => {
  expect(refusalOf('search', 'C-K')).toBeUndefined()
  expect(refusalOf('search', 'A-ArrowDown')).toBeUndefined()
})

// The letters that stand for the held keys in a name are letters of the keyboard too.
test('a combination is written key by key', () => {
  expect(capsOf('C-S-Period')).toEqual(['Ctrl', 'Shift', '.'])
  expect(capsOf('C-S')).toEqual(['Ctrl', 'S'])
  expect(capsOf('A-ArrowDown')).toEqual(['Alt', '↓'])
})
