import { describe, expect, it } from 'vitest'
import { offersFor } from './offers'

const look = { theme: 'light', letters: 'normal' } as const
const offered = (typed: string) => offersFor(typed, look, false).map(({ setting, after }) => `${setting}:${after}`)

describe('what the search offers to change', () => {
  it('offers by the word typed, whole or begun, with or without accents', () => {
    expect(offered('escuro')).toEqual(['theme:dark'])
    expect(offered('Tamanho da letra')).toEqual(['letters:large'])
    expect(offered('modo avan')).toEqual(['mode:complete'])
  })

  it('offers nothing that is already so, nor for a word too short or of something else', () => {
    expect(offered('claro')).toEqual([])
    expect(offered('esc')).toEqual([])
    expect(offered('orçamento escuro')).toEqual([])
  })
})
