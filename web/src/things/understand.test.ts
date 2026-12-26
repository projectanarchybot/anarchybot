import { describe, expect, it } from 'vitest'
import type { Language } from '../lib/preferences'
import { quantityOf, splitMany, understand, type Understood } from './understand'

// A Tuesday morning.
const now = new Date(2026, 11, 22, 9, 41)

const spent = (title: string, cents: number, day: string, category?: string, currency = 'BRL') =>
  ({ kind: 'expense', title, cents, currency, day, category }) as Understood
const owed = (title: string, cents: number, day: string, category?: string, currency = 'BRL') =>
  ({ kind: 'bill', title, cents, currency, day, category }) as Understood
const listed = (titles: string[], list?: string) => ({ kind: 'entry', titles, list }) as Understood
const reminder = (title: string, day?: string) => ({ kind: 'reminder', title, day }) as Understood

const SENTENCES: Record<Language, [string, Understood][]> = {
  pt: [
    ['paguei 180 de combustível ontem', spent('Combustível', 18_000, '2026-12-21', 'transport')],
    ['gastei R$ 32,50 na padaria', spent('Padaria', 3_250, '2026-12-22', 'market')],
    ['12 reais de café anteontem', spent('Café', 1_200, '2026-12-20', 'eating')],
    ['comprei um presente 89,90 ontem', spent('Presente', 8_990, '2026-12-21')],
    ['gasto de 50 no uber sábado', spent('Uber', 5_000, '2026-12-19', 'transport')],
    ['conta de luz 214,90 vence sexta', owed('Conta de luz', 21_490, '2026-12-25', 'home')],
    ['boleto da escola 980 em 10 dias', owed('Boleto da escola', 98_000, '2027-01-01')],
    ['comprar café, ovos e pão', listed(['Café', 'Ovos', 'Pão'])],
    ['leite na lista de compras', listed(['Leite'], 'Compras')],
    ['protetor solar pra lista mala', listed(['Protetor solar'], 'Mala para Recife')],
    ['lembrar de ligar pra Helena amanhã', reminder('Ligar pra Helena', '2026-12-23')],
    ['pagar o aluguel dia 5', reminder('Pagar o aluguel', '2027-01-05')],
    ['dentista 30/12', reminder('Dentista', '2026-12-30')],
    ['ligar para o médico sexta', reminder('Ligar para o médico', '2026-12-25')],
    ['regar as plantas', reminder('Regar as plantas')],
    // A number alone is not money.
    ['o apartamento é o 42', reminder('Apartamento é o 42')],
  ],
  en: [
    ['paid 40 dollars for lunch yesterday', spent('Lunch', 4_000, '2026-12-21', 'eating', 'USD')],
    ['spent $12.50 at the pharmacy', spent('Pharmacy', 1_250, '2026-12-22', 'health', 'USD')],
    ['20 € taxi the day before yesterday', spent('Taxi', 2_000, '2026-12-20', 'transport', 'EUR')],
    ['electricity bill 80 due friday', owed('Electricity bill', 8_000, '2026-12-25', 'home', 'USD')],
    ['add milk and eggs to the shopping list', listed(['Milk', 'Eggs'], 'Shopping')],
    ['buy bread', listed(['Bread'])],
    ['remind me to call Helena tomorrow', reminder('Call Helena', '2026-12-23')],
    ['water the plants', reminder('Water the plants')],
  ],
  es: [
    ['gasté 32 en la panadería ayer', spent('Panadería', 3_200, '2026-12-21', 'market', 'USD')],
    ['recibo de la luz 214,90 vence el viernes', owed('Recibo de la luz', 21_490, '2026-12-25', 'home', 'USD')],
    ['comprar café y huevos en la lista súper', listed(['Café', 'Huevos'], 'Súper')],
    ['recuérdame llamar a Helena mañana', reminder('Llamar a Helena', '2026-12-23')],
    ['regar las plantas', reminder('Regar las plantas')],
  ],
}

describe.each(['pt', 'en', 'es'] as const)('a quick note in %s', (language) => {
  const lists = language === 'en' ? ['Shopping'] : ['Compras', 'Mala para Recife']
  it.each(SENTENCES[language])('%s', (typed, meant) => {
    expect(understand(typed, language, now, lists)).toEqual(meant)
  })
})

it('splits many things written at once, and tells how much of each', () => {
  expect(splitMany('2 pacotes de café, ovos e pão', 'pt').map(quantityOf)).toEqual([
    { title: 'Café', quantity: '2 pacotes' },
    { title: 'Ovos' },
    { title: 'Pão' },
  ])
  expect(splitMany('  ', 'en')).toEqual([])
})
