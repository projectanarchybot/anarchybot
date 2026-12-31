/** Numbers as a person types them, and amounts in cents. */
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

const SYMBOL = /^(?:R\$|US\$|\$|€|£)|(?:R\$|US\$|\$|€|£)$/

/**
 * With both marks, the last one holds the decimals and the other groups the thousands; a mark
 * written twice groups. A lone mark before exactly three digits cannot be told apart: in money,
 * read without a language, it groups, for no money is written with thousandths, and in any other
 * number it is what the mark is in the language the person reads in.
 */
export function readNumber(text: string, language?: string): number | undefined {
  let digits = text.replace(/\s/g, '')
  let sign = 1
  const signed = () => {
    if (sign < 0 || !/^[-−]/.test(digits)) return
    sign = -1
    digits = digits.slice(1)
  }
  signed()
  digits = digits.replace(SYMBOL, '')
  signed()
  if (!/^[.,]*\d[\d.,]*$/.test(digits)) return undefined
  const at = Math.max(digits.lastIndexOf('.'), digits.lastIndexOf(','))
  if (at < 0) return sign * Number(digits)
  const mark = digits[at]!
  const before = digits.slice(0, at)
  const groups = language === undefined || mark === (language.startsWith('en') ? ',' : '.')
  const loneThree = groups && /^[1-9]\d{0,2}$/.test(before) && digits.length - at === 4
  const [whole, part] = loneThree || before.includes(mark) ? [digits, ''] : [before, digits.slice(at + 1)]
  const separator = /[.,]/.exec(whole)?.[0]
  if (separator && !new RegExp(`^\\d{1,3}(\\${separator}\\d{3})*$`).test(whole)) return undefined
  return sign * Number(`${whole.replace(/[.,]/g, '')}.${part}`)
}

/** The cents of an amount found among other words, whatever its sign. */
export function cents(text: string): number | undefined {
  const amount = readNumber(text.replace(/[^\d.,]/g, '').replace(/[.,]+$/, ''))
  return amount === undefined ? undefined : Math.round(amount * 100)
}

/** A number that is not money as it is typed in this language, which `readNumber` reads back. */
export const typedNumber = (value: number): string =>
  new Intl.NumberFormat(t.language, { useGrouping: false, maximumFractionDigits: 20 }).format(value)

/** The amount as it is typed in this language, without the symbol. */
export const typedAmount = (value: number): string =>
  new Intl.NumberFormat(t.language, { minimumFractionDigits: 2 }).format(value / 100)
