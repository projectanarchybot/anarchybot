import { expect, test } from 'vitest'
import { newest, portion } from './pace'

const shown = (line: string, waiting: string) => waiting.slice(0, portion(line, waiting))

test('lets words out whole, and more of them when more wait', () => {
  expect(shown('', 'abc')).toBe('abc')
  expect(shown('', 'Somando os gastos de dezembro')).toBe('Somando')
  expect(shown('', 'palavra '.repeat(50)).length).toBeGreaterThanOrEqual(40)
  expect(shown('', 'umapalavrasemfim')).toBe('umapalavrasemfim')
})

test('does not stop in the middle of a link, of code, of a table or of a fence', () => {
  expect(shown('', 'veja [o guia todo](https://exemplo.com) agora mesmo')).toBe('veja [o guia todo](https://exemplo.com)')
  expect(shown('', 'rode `cargo test agora` e pronto')).toBe('rode `cargo test agora`')
  expect(shown('| a | ', 'b c d e | f |\n| g |')).toBe('b c d e | f |\n')
  expect(shown('```', 'rust ignore\nfn main() {}')).toBe('rust ignore\n')
  expect(shown('', 'veja [o guia')).toBe('veja [o guia')
})

test('splits the end of a text into what just came', () => {
  expect(newest('um dois três', [{ length: 5 }, { length: 5 }])).toEqual({
    head: 'um',
    pieces: [{ length: 5, text: ' dois' }, { length: 5, text: ' três' }],
  })
  expect(newest('oi', [{ length: 9 }])).toEqual({ head: '', pieces: [{ length: 9, text: 'oi' }] })
})
