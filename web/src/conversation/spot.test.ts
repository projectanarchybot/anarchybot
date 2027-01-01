import { describe, expect, it } from 'vitest'
import cases from '../../../crates/store/src/shapes_cases.json' with { type: 'json' }
import { spot } from './spot'
import saidCases from '../../../crates/store/src/said_cases.json' with { type: 'json' }
import usual from '../../../crates/store/src/usual.json' with { type: 'json' }

const found = (text: string) => spot(text).map(({ from, to }) => text.slice(from, to))

describe('what looks like a password before it is sent', () => {
  // Catches a warning over an ordinary sentence, which teaches people to send without reading it.
  it('raises no alarm over ordinary sentences', () => {
    expect(usual).toHaveLength(200)
    expect(usual.filter((sentence) => spot(sentence).length > 0)).toEqual([])
  })

  // The server covers by the same table: what one tells, the other does.
  it('tells the keys the server tells', () => {
    for (const { before, key, after } of cases) {
      const written = key.join('')
      expect(found(`${before}${written}${after}`), `${before}${written}`).toEqual(written ? [written] : [])
    }
  })

  // The server covers by the same table and the same cases.
  it('tells what is said to be a password', () => {
    for (const { text, value } of saidCases) {
      expect(found(text), text).toEqual(value ? [value] : [])
    }
  })
})
