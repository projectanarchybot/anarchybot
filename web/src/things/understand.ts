/**
 * What was meant by a quick note, by rules of ours and no AI: an amount, a day, a list. What no
 * rule reads becomes a reminder without a date, so that nothing is ever lost.
 */
import type { Category } from './categories'
import { cents, homeCurrency } from './money'
import type { Language } from '../lib/preferences'

export type Understood =
  | { kind: 'expense' | 'bill'; title: string; cents: number; currency: string; day?: string; category?: Category }
  | { kind: 'entry'; titles: string[]; list?: string }
  | { kind: 'reminder'; title: string; day?: string }

type Rules = {
  spent: RegExp
  bill: RegExp
  currencyWords: RegExp
  today: RegExp
  tomorrow: RegExp
  yesterday: RegExp
  beforeYesterday: RegExp
  inDays: RegExp
  dayOfMonth: RegExp
  weekdays: string[]
  /** Words that lead to the day or the amount and are no part of the title. */
  filler: RegExp
  remind: RegExp
  buy: RegExp
  toList: RegExp
  and: RegExp
  categories: Record<Category, RegExp>
}

/** Letters with accents are letters too, so the bounds of a word are told by hand. */
const word = (alternatives: string): RegExp => new RegExp(`(?<!\\p{L})(?:${alternatives})(?!\\p{L})`, 'iu')

const RULES: Record<Language, Rules> = {
  pt: {
    spent: word('paguei|gastei|comprei|gasto'),
    bill: word('conta|boleto|fatura|vence|vencimento|pagar'),
    currencyWords: word('reais|real'),
    today: word('hoje'),
    tomorrow: word('amanhã|amanha'),
    yesterday: word('ontem'),
    beforeYesterday: word('anteontem'),
    inDays: /(?<!\p{L})em (\d{1,2}) dias?(?!\p{L})/iu,
    dayOfMonth: /(?<!\p{L})(?:no )?dia (\d{1,2})(?!\p{L}|\d)/iu,
    weekdays: ['domingo', 'segunda', 'terça', 'quarta', 'quinta', 'sexta', 'sábado'],
    filler: word('paguei|gastei|comprei|gasto|vence|vencimento|de|da|do|no|na|em|com|para|pra|o|a|um|uma|feira'),
    remind: /^(?:me )?(?:lembrar|lembra|lembre)(?: de| que)? /iu,
    buy: /^(?:comprar|compra) /iu,
    toList: /[\s,]+(?:na|para a|pra) lista(?: de)?\s*([\p{L}\d ]*)$/iu,
    and: / e /iu,
    categories: {
      market: word('mercado|supermercado|feira|padaria|açougue'),
      home: word('aluguel|luz|água|agua|internet|condomínio|gás'),
      transport: word('combustível|combustivel|gasolina|etanol|uber|táxi|taxi|ônibus|onibus|metrô|estacionamento|pedágio'),
      eating: word('restaurante|lanche|almoço|almoco|jantar|pizza|café|cafe|bar'),
      health: word('farmácia|farmacia|remédio|remedio|médico|medico|dentista|exame'),
    },
  },
  en: {
    spent: word('paid|spent|bought'),
    bill: word('bill|invoice|due|pay'),
    currencyWords: word('dollars?|bucks?'),
    today: word('today'),
    tomorrow: word('tomorrow'),
    yesterday: word('yesterday'),
    beforeYesterday: word('the day before yesterday'),
    inDays: /(?<!\p{L})in (\d{1,2}) days?(?!\p{L})/iu,
    dayOfMonth: /(?<!\p{L})(?:on )?the (\d{1,2})(?:st|nd|rd|th)(?!\p{L})/iu,
    weekdays: ['sunday', 'monday', 'tuesday', 'wednesday', 'thursday', 'friday', 'saturday'],
    filler: word('paid|spent|bought|due|of|on|for|at|the|a|an|in|with'),
    remind: /^remind me (?:to |that )?/iu,
    buy: /^(?:buy|get) /iu,
    toList: /[\s,]+(?:to|on) (?:the |my )?([\p{L}\d ]*?)\s*list$/iu,
    and: / and /iu,
    categories: {
      market: word('groceries|grocery|supermarket|bakery'),
      home: word('rent|power|electricity|water|internet'),
      transport: word('fuel|gas|petrol|uber|taxi|bus|metro|parking|toll'),
      eating: word('restaurant|lunch|dinner|pizza|coffee|bar'),
      health: word('pharmacy|medicine|doctor|dentist|exam'),
    },
  },
  es: {
    spent: word('pagué|pague|gasté|gaste|compré|compre|gasto'),
    bill: word('cuenta|factura|recibo|boleta|vence|vencimiento|pagar'),
    currencyWords: word('pesos?|euros?|dólares|dolares|dólar|dolar'),
    today: word('hoy'),
    tomorrow: word('mañana'),
    yesterday: word('ayer'),
    beforeYesterday: word('anteayer|antier'),
    inDays: /(?<!\p{L})en (\d{1,2}) d[ií]as?(?!\p{L})/iu,
    dayOfMonth: /(?<!\p{L})(?:el )?d[ií]a (\d{1,2})(?!\p{L}|\d)/iu,
    weekdays: ['domingo', 'lunes', 'martes', 'miércoles', 'jueves', 'viernes', 'sábado'],
    filler: word('pagué|pague|gasté|gaste|compré|compre|gasto|vence|vencimiento|de|del|en|con|para|el|la|los|las|un|una'),
    remind: /^(?:recu[eé]rdame|recordarme|recordar|acu[eé]rdame)(?: de| que)? /iu,
    buy: /^(?:comprar|compra) /iu,
    toList: /[\s,]+(?:en|a) la lista(?: de)?\s*([\p{L}\d ]*)$/iu,
    and: / y /iu,
    categories: {
      market: word('súper|super|supermercado|mercado|panadería|panaderia|carnicería|carniceria'),
      home: word('alquiler|renta|luz|agua|internet|gas'),
      transport: word('combustible|gasolina|uber|taxi|autobús|autobus|camión|metro|estacionamiento|peaje'),
      eating: word('restaurante|almuerzo|comida|cena|pizza|café|cafe|bar'),
      health: word('farmacia|medicina|remedio|médico|medico|dentista|examen'),
    },
  },
}

const CURRENCIES: [RegExp, string][] = [
  [/R\$/i, 'BRL'],
  [/US\$|\$/, 'USD'],
  [/€/, 'EUR'],
]

const AMOUNT = /(?:R\$|US\$|\$|€)\s?\d[\d.,]*|\d[\d.,]*(?:\s?(?:€|R\$))?/iu

const dateOfDay = (day: Date): string =>
  `${day.getFullYear()}-${String(day.getMonth() + 1).padStart(2, '0')}-${String(day.getDate()).padStart(2, '0')}`

const shifted = (now: Date, days: number): string => {
  const day = new Date(now)
  day.setDate(day.getDate() + days)
  return dateOfDay(day)
}

/**
 * The day said, and the words without it. A weekday or a day of the month points back for what was
 * spent and ahead for what is still to come.
 */
function dayIn(text: string, rules: Rules, now: Date, past: boolean): { day?: string; rest: string } {
  const found = (pattern: RegExp, days: number) => (pattern.test(text) ? { day: shifted(now, days), rest: text.replace(pattern, ' ') } : undefined)
  const said = found(rules.beforeYesterday, -2) ?? found(rules.yesterday, -1) ?? found(rules.tomorrow, 1) ?? found(rules.today, 0)
  if (said) return said
  const later = rules.inDays.exec(text)
  if (later) return { day: shifted(now, Number(later[1])), rest: text.replace(rules.inDays, ' ') }
  const slash = /(?<!\d)(\d{1,2})\/(\d{1,2})(?!\d)/.exec(text)
  if (slash) {
    const [all, day, month] = slash
    const at = new Date(now.getFullYear(), Number(month) - 1, Number(day))
    if (!past && at < new Date(now.getFullYear(), now.getMonth(), now.getDate())) at.setFullYear(at.getFullYear() + 1)
    return { day: dateOfDay(at), rest: text.replace(all, ' ') }
  }
  const ofMonth = rules.dayOfMonth.exec(text)
  if (ofMonth) {
    const at = new Date(now.getFullYear(), now.getMonth(), Number(ofMonth[1]))
    const passed = at.getDate() < now.getDate()
    if (!past && passed) at.setMonth(at.getMonth() + 1)
    if (past && at.getDate() > now.getDate()) at.setMonth(at.getMonth() - 1)
    return { day: dateOfDay(at), rest: text.replace(rules.dayOfMonth, ' ') }
  }
  for (const [index, name] of rules.weekdays.entries()) {
    const pattern = new RegExp(`(?<!\\p{L})${name}(?:-feira)?(?!\\p{L})`, 'iu')
    if (!pattern.test(text)) continue
    const ahead = (index - now.getDay() + 7) % 7
    return { day: shifted(now, past ? (ahead === 0 ? 0 : ahead - 7) : ahead || 7), rest: text.replace(pattern, ' ') }
  }
  return { rest: text }
}

export const capitalized = (words: string): string => words.charAt(0).toLocaleUpperCase() + words.slice(1)

/** What is left once the words that only join the rest are gone from both ends. */
function titleIn(text: string, rules: Rules): string {
  const words = text.replace(/[,;.!]+(?=\s|$)/g, ' ').split(/\s+/).filter(Boolean)
  const filler = (one: string) => rules.filler.test(one) && one.replace(rules.filler, '') === ''
  while (words.length > 0 && filler(words[0]!)) words.shift()
  while (words.length > 0 && filler(words.at(-1)!)) words.pop()
  return capitalized(words.join(' '))
}

/** "café, ovos e pão" as the things meant. */
export function splitMany(text: string, language: Language): string[] {
  return text
    .split(/[,;\n]/)
    .flatMap((part) => part.split(RULES[language].and))
    .map((part) => part.trim())
    .filter(Boolean)
}

/** "2 pacotes de café": how much, and of what. */
export function quantityOf(text: string): { title: string; quantity?: string } {
  const found = /^(\d+(?:[.,]\d+)?\s*(?:pacotes?|packs?|paquetes?|cajas?|botellas?|docenas?|litros?|l|kg|g|un|unidades?|caixas?|boxes?|latas?|cans?|garrafas?|bottles?|dúzias?|dozen)?)\s+(?:de |of )?(.+)$/iu.exec(text)
  return found ? { title: capitalized(found[2]!), quantity: found[1]!.trim() } : { title: capitalized(text) }
}

function listNamed(written: string, lists: string[]): string | undefined {
  const wanted = written.trim().toLowerCase()
  if (!wanted) return undefined
  return lists.find((one) => one.toLowerCase() === wanted) ?? lists.find((one) => one.toLowerCase().includes(wanted)) ?? capitalized(written.trim())
}

export function understand(typed: string, language: Language, now: Date, lists: string[] = []): Understood {
  const rules = RULES[language]
  const text = typed.trim()

  const toList = rules.toList.exec(text)
  const bought = rules.buy.exec(text)
  if (toList || bought) {
    const without = text.replace(rules.toList, '').replace(rules.buy, '').replace(/^(?:add|adicionar|põe|pôr|anotar|agrega|agregar|añade|añadir|anota) /iu, '')
    const titles = splitMany(without, language).map(capitalized)
    if (titles.length > 0) return { kind: 'entry', titles, list: toList ? listNamed(toList[1]!, lists) : undefined }
  }

  const spent = rules.spent.test(text)
  const owed = !spent && rules.bill.test(text)
  const hasCurrency = (words: string) => CURRENCIES.some(([symbol]) => symbol.test(words)) || rules.currencyWords.test(words)
  // What was paid happened; a bill and what is to be remembered are still to come.
  const { day, rest } = dayIn(text, rules, now, spent || (!owed && hasCurrency(text)))
  const amount = AMOUNT.exec(rest)
  if (amount && (spent || owed || hasCurrency(rest))) {
    const value = cents(amount[0])
    if (value !== undefined && value > 0) {
      const currency = CURRENCIES.find(([symbol]) => symbol.test(amount[0]))?.[1] ?? homeCurrency(language)
      const title = titleIn(rest.replace(amount[0], ' ').replace(rules.currencyWords, ' '), rules)
      const category = (Object.keys(rules.categories) as Category[]).find((one) => rules.categories[one].test(title))
      return {
        kind: owed ? 'bill' : 'expense',
        title: title || capitalized(text),
        cents: value,
        currency,
        day: day ?? (owed ? undefined : shifted(now, 0)),
        category,
      }
    }
  }

  const reminder = titleIn(rest.replace(rules.remind, ''), rules)
  return { kind: 'reminder', title: reminder || capitalized(text), day }
}
