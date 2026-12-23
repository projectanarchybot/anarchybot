import { describe, expect, it } from 'vitest'
import en from './pages/en'
import pt from './pages/pt'

describe('what is offered ready', () => {
  it('has the same entries in both languages', () => {
    for (const pick of [(words: typeof pt) => words.laterBots.bots, (words: typeof pt) => words.firstUse.bots, (words: typeof pt) => words.routinesPage.examples]) {
      expect(Object.keys(pick(en))).toEqual(Object.keys(pick(pt)))
    }
  })

  it('tells each bot little, as it is paid at each turn', () => {
    for (const words of [pt, en]) {
      for (const bot of Object.values(words.laterBots.bots)) expect(bot.instructions.length).toBeLessThan(400)
    }
  })
})
