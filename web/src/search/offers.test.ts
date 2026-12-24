import { beforeAll, describe, expect, it } from 'vitest'
import { speakPages } from '../lib/page-texts'
import { offersFor } from './offers'

const look = { theme: 'light', letters: 'normal' } as const
const offered = (typed: string) => offersFor(typed, look, false).map(({ setting, after }) => `${setting}:${after}`)

describe('what the search offers to change', () => {
  // Tests speak English.
  beforeAll(speakPages)

  it('offers by the words typed, whole or begun', () => {
    expect(offered('dark')).toEqual(['theme:dark'])
    expect(offered('Letter size')).toEqual(['letters:large'])
    expect(offered('advanced mo')).toEqual(['mode:complete'])
  })

  it('offers nothing that is already so, nor for a word too short or of something else', () => {
    expect(offered('light')).toEqual([])
    expect(offered('dar')).toEqual([])
    expect(offered('dark coffee')).toEqual([])
  })
})
