/** Amounts as a person types them, in cents. */
import { t } from '../lib/page-texts'

/** The currency meant by an amount typed without one, by the language of the screen. */
export const homeCurrency = (language: string = t.language): string => (language.startsWith('pt') ? 'BRL' : 'USD')

/** Those a card may be in, by their symbol. */
export const CARD_CURRENCIES = [
  ['BRL', 'R$'],
  ['USD', 'US$'],
  ['EUR', '€'],
  ['GBP', '£'],
] as const

/** The currency of an amount typed with its symbol; "$" alone is the dollar. */
export const currencyNamed = (text: string): string | undefined =>
  [...CARD_CURRENCIES, ['USD', '$']].find(([, symbol]) => text.includes(symbol!))?.[0]

/**
 * "1.204,50", "1,204.50" and "32" alike: a separator followed by one or two digits is the one of
 * the cents, the others only group.
 */
export function cents(text: string): number | undefined {
  const digits = text.replace(/[^\d.,]/g, '')
  if (!/\d/.test(digits)) return undefined
  const part = /[.,](\d{1,2})$/.exec(digits)
  const whole = (part ? digits.slice(0, -part[0].length) : digits).replace(/[.,]/g, '')
  return Number(whole || '0') * 100 + Number((part?.[1] ?? '').padEnd(2, '0') || '0')
}

/** The amount as it is typed in this language, without the symbol. */
export const typedAmount = (value: number): string =>
  new Intl.NumberFormat(t.language, { minimumFractionDigits: 2 }).format(value / 100)
