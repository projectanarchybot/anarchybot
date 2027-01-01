import { expect, test } from 'vitest'
import en from '../lib/words/pages/registrations-en'
import es from '../lib/words/pages/registrations-es'
import pt from '../lib/words/pages/registrations-pt'
import { guided, stepsOf } from './registration'

test('every step of every registration is told in every language', () => {
  for (const words of [pt, en, es]) {
    for (const [provider, texts] of Object.entries(words.guides)) {
      const steps = stepsOf(words, provider as keyof typeof words.guides)
      expect([provider, steps.length]).toEqual([provider, texts.length])
      expect(steps.filter((step) => !step.text)).toEqual([])
    }
  }
})

// Catches a guide of a developer console that comes back to the screen of whoever only wants to link.
test('nothing is told of registering what only our registration opens', () => {
  for (const provider of ['google', 'github', 'slack'] as const) expect(guided(provider)).toBe(false)
  for (const words of [pt, en, es]) expect(Object.keys(words.guides).every((provider) => guided(provider as keyof typeof words.guides))).toBe(true)
})
