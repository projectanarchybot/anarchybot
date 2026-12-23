import { describe, expect, it } from 'vitest'
import { parse } from '../lib/markdown-blocks'
import { folded } from './folding'

const paragraphs = (n: number) => parse(Array.from({ length: n }, (_, i) => `Parágrafo ${i + 1}.`).join('\n\n'))

describe('folded', () => {
  it('leaves what fits in about two screens as it is', () => {
    expect(folded(paragraphs(60))).toBeUndefined()
  })

  it('shows the beginning of a taller one and says how many pages are left', () => {
    const long = folded(paragraphs(70))!
    expect(long.head.filter((block) => block.type === 'paragraph')).toHaveLength(8)
    expect(long.pages).toBe(2)
  })

  it('cuts a single list between its items', () => {
    const list = parse(Array.from({ length: 80 }, (_, i) => `${i + 1}. item`).join('\n'))
    const long = folded(list)!
    expect(long.head.map((block) => block.type)).toEqual(['list'])
    expect(long.rest[0]).toMatchObject({ type: 'list', start: 9 })
  })
})
