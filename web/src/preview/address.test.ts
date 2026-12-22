import { expect, test } from 'vitest'
import { readAddress, writeAddress } from './address'

test('an address of this computer, however it is written', () => {
  expect(readAddress('5173')).toEqual({ port: 5173, path: '/' })
  expect(readAddress(' :5173/pagar ')).toEqual({ port: 5173, path: '/pagar' })
  expect(readAddress('http://127.0.0.1:80/a?b=1')).toEqual({ port: 80, path: '/a?b=1' })
  expect(writeAddress({ port: 5173, path: '/pagar' })).toBe('localhost:5173/pagar')
})

test('nothing of another computer, and no port that does not exist', () => {
  for (const written of ['', 'evil.example', 'evil.example:80', 'localhost', '0', '65536', '//5173']) {
    expect(readAddress(written), written).toBeUndefined()
  }
})
