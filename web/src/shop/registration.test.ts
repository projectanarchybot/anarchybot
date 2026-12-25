import { expect, test } from 'vitest'
import en from '../lib/words/pages/registrations-en'
import pt from '../lib/words/pages/registrations-pt'
import { stepsOf } from './registration'

test('every step of every registration is told in both languages', () => {
  for (const words of [pt, en]) {
    for (const [provider, texts] of Object.entries(words.guides)) {
      const steps = stepsOf(words, provider as keyof typeof words.guides)
      expect([provider, steps.length]).toEqual([provider, texts.length])
      expect(steps.filter((step) => !step.text)).toEqual([])
    }
  }
})
