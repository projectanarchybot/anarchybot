import { describe, expect, it } from 'vitest'
import { ready } from './demo/teams'
import en from './words/pages/en'
import pt from './words/pages/pt'

describe.each([
  ['pt', pt],
  ['en', en],
])('the words of the ready teams, %s', (_, words) => {
  it.each(ready)('name every bot and number of $key', ({ key, bots, numbers }) => {
    const said = words.teams.ready[key]
    expect(Object.keys(said.bots).sort()).toEqual(bots.map((bot) => bot.key).sort())
    expect(Object.keys(said.numbers)).toEqual(numbers)
  })
})
