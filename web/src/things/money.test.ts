import { describe, expect, it } from 'vitest'
import { cents, readNumber } from './money'

describe('a number a person typed', () => {
  it.each([
    ['1.500', 1500, 1.5],
    ['1,500', 1.5, 1500],
    ['1.500,75', 1500.75, 1500.75],
    ['1,500.75', 1500.75, 1500.75],
    ['1.5', 1.5, 1.5],
    ['1,5', 1.5, 1.5],
    ['1.234.567', 1234567, 1234567],
    ['0.500', 0.5, 0.5],
    ['1500.250', 1500.25, 1500.25],
    ['.5', 0.5, 0.5],
    [' 1 500 ', 1500, 1500],
    ['-12', -12, -12],
    ['R$ -3,50', -3.5, -3.5],
    ['-US$ 3.50', -3.5, -3.5],
    ['12 €', 12, 12],
  ])('%s is read in the language of who typed it', (written, pt, en) => {
    expect([readNumber(written, 'pt-BR'), readNumber(written, 'es'), readNumber(written, 'en')]).toEqual([pt, pt, en])
  })

  it('has no thousandths when it is money', () => {
    expect(['1.500', '1,500', 'R$ 1.500', '1,5'].map((written) => readNumber(written))).toEqual([1500, 1500, 1500, 1.5])
    expect(['R$ 1.204,50', 'US$ 32', 'R$ 84,90.', 'nada'].map(cents)).toEqual([120450, 3200, 8490, undefined])
  })

  it('is not guessed where there is none', () => {
    for (const written of ['', '-', '.', 'doze', '12 km', '1.2.3', '1.50,000', '1e3']) expect(readNumber(written, 'pt-BR'), written).toBeUndefined()
  })
})
