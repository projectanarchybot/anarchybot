import { describe, expect, it } from 'vitest'
import { cleanSaid } from './clean'

describe('what was dictated, without the hesitations', () => {
  it.each([
    ['É... quero marcar dentista amanhã.', 'Quero marcar dentista amanhã.'],
    ['Quero marcar, hum, dentista.', 'Quero marcar, dentista.'],
    ['Ééé amanhã ãh às 15:30.', 'Amanhã às 15:30.'],
    ['Eu quero, eu quero marcar.', 'Eu quero marcar.'],
    ['Eu eu vou pagar a a conta.', 'Eu vou pagar a a conta.'],
    ['Preciso do do recibo.', 'Preciso do recibo.'],
    ['Pronto. Para o para o almoço, arroz.', 'Pronto. Para o almoço, arroz.'],
  ])('%s', (said, clean) => expect(cleanSaid(said, 'pt')).toBe(clean))

  it.each([
    ['Um, I want to, er, book a table.', 'I want to, book a table.'],
    ['I I think we should, we should go.', 'I think we should, we should go.'],
    ['The the meeting is, uhm, tomorrow.', 'The meeting is, tomorrow.'],
    ['I want, I want two.', 'I want two.'],
  ])('%s', (said, clean) => expect(cleanSaid(said, 'en')).toBe(clean))

  it.each([
    ['Eh, quiero reservar, mmm, una mesa.', 'Quiero reservar, una mesa.'],
    ['Yo quiero, yo quiero marcar.', 'Yo quiero marcar.'],
    // A word that means something stays.
    ['Este es el precio.', 'Este es el precio.'],
  ])('%s', (said, clean) => expect(cleanSaid(said, 'es')).toBe(clean))

  it.each([
    // "É" is a verb, "tipo" a word and "um" a number.
    'É importante. O problema é o preço.',
    'Que tipo de coisa é essa?',
    'Quero um pão e um café.',
    'Um um dois é o código.',
    // Numbers, names and words said twice on purpose.
    'São 10 10 reais no total.',
    'Marina, Marina, vem cá.',
    'Está muito muito bom.',
    'Não, não pode.',
    'De a a z.',
    'Hã?',
  ])('leaves as it was said: %s', (said) => expect(cleanSaid(said, 'pt')).toBe(said))

  it.each(['He went to the ER today.', 'That that you said had had an effect.', 'It was 5 5 in the end.'])('leaves as it was said: %s', (said) =>
    expect(cleanSaid(said, 'en')).toBe(said),
  )

  it('takes "um" for a word of Portuguese in what is said in Portuguese with the screen in English', () => {
    expect(cleanSaid('Não, um momento.', 'en')).toBe('Não, um momento.')
  })

  it('never leaves nothing', () => expect(cleanSaid('Hum...', 'pt')).toBe('Hum...'))
})
