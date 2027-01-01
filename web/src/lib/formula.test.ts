import { describe, expect, it } from 'vitest'
import { readFormula } from './formula'

describe('readFormula', () => {
  it('reads a sum of fractions with what goes under and over the sign', () => {
    expect(readFormula('\\sum_{i=1}^{n} \\frac{i}{2}')).toMatchObject({
      tag: 'mrow',
      children: [{ tag: 'munderover' }, { tag: 'mfrac' }],
    })
  })

  it('keeps the words of \\text as they are', () => {
    expect(readFormula('\\text{valor total}')).toEqual({ tag: 'mtext', text: 'valor total', upright: true })
  })

  // What it does not know is shown as written, never guessed.
  it.each(['\\href{javascript:alert(1)}{x}', '\\begin{matrix}1\\end{matrix}', '\\frac{1}', 'x^', 'a}', `${'{'.repeat(40)}x${'}'.repeat(40)}`, 'x'.repeat(2001)])(
    'does not read %s',
    (source) => {
      expect(readFormula(source)).toBeUndefined()
    },
  )

  it('gives markup as characters, for the screen to write as text', () => {
    expect(JSON.stringify(readFormula('<img>'))).toContain('"text":"<"')
  })
})
