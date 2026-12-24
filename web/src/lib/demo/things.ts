/** The money, the lists and the health of the drawings, and what asking about them does in the demo. */
import { dateOf } from '../page-format'
import { Refusal, type Item, type ItemQuestion, type KindCount, type ListChange, type Money, type MoneyMonth, type Workspace } from '../protocol'
import { newId } from '../route'
import { thing } from './board'
import { at, DAY, yesterday } from './data'
import { dayWorkspace } from './day'
import { replaced, without } from './settings'

const PAGE = 100

export const thingsWorkspace: Workspace = {
  ...dayWorkspace,
  requests: [],
  calendarOf: ['owner'],
  people: [
    { id: 'owner', name: 'Marina' },
    { id: 'caio', name: 'Caio' },
  ],
}

const inDays = (days: number): string => dateOf(Date.now() + days * DAY)

/** A day of this week, Monday being 0. */
const ofWeek = (day: number): string => inDays(day - ((new Date().getDay() + 6) % 7))

/** The first day of the month, `back` months ago. */
function monthStart(back = 0): string {
  const now = new Date()
  return dateOf(new Date(now.getFullYear(), now.getMonth() - back, 1).getTime())
}

const money = (cents: number) => ({ cents, currency: 'BRL' })

const item = (id: string, kind: string, title: string, more: Partial<Item> = {}): Item => thing(id, title, { kind, ...more })

const entry = (list: string, title: string, more: Partial<Item> = {}): Item =>
  item(`${list}-${title}`, 'entry', title, { list, ...more })

const many = (count: number, make: (at: number) => Item): Item[] => Array.from({ length: count }, (_, at) => make(at))

const expense = (title: string, cents: number, category: string, day: string, from?: 'photo' | 'voice'): Item =>
  item(`gasto-${title}`, 'expense', title, { day, data: { amount: money(cents), category, ...(from && { from }) } })

const meal = (title: string, ingredients: string[], ahead: number): Item =>
  item(`prato-${title}`, 'meal', title, { day: inDays(ahead), madeBy: 'Dora', data: { ingredients } })

const subscription = (title: string, cents: number, used = inDays(0)): Item =>
  item(`assinatura-${title}`, 'subscription', title, { data: { amount: money(cents), every: 'month', used } })

const medicine = (id: string, title: string, dose: string, times: string[], data: Record<string, unknown> = {}): Item =>
  item(id, 'medicine', title, { data: { dose, times, ...data }, day: inDays(0) })

/** In the order they were written; a list shows the latest first. */
const drawn = (): Item[] => [
  entry('Compras', 'Pão', { doneAt: at(8, 0) }),
  entry('Compras', 'Leite', { doneAt: Date.now() }),
  entry('Compras', 'Tomate', { madeBy: 'Dora', text: 'para o jantar' }),
  entry('Compras', 'Ovos'),
  entry('Compras', 'Café', { data: { quantity: '2 pacotes' } }),
  ...many(8, (at) => entry('Mala para Recife', `Coisa da mala ${at + 1}`, { owner: 'owner' })),
  ...many(5, (at) => entry('Ideias de presente', `Ideia ${at + 1}`, { owner: 'owner' })),
  ...many(30, (at) => item(`contato-${at}`, 'contact', `Contato ${at + 1}`, { owner: 'owner' })),
  item('ze', 'contact', 'Zé', { owner: 'owner', data: { how_known: 'Oficina', phones: ['11 90000-0002'], last_talked: inDays(-5) } }),
  item('helena', 'contact', 'Helena', { owner: 'owner', data: { how_known: 'Sua mãe', birthday: `1960-${inDays(6).slice(5)}`, phones: ['11 90000-0001'] } }),
  ...many(3, (at) => item(`ler-${at}`, 'bookmark', `Para ler ${at + 1}`, { owner: 'owner', data: { address: 'https://exemplo.com' } })),
  item('suculentas', 'bookmark', 'Como cuidar de suculentas', { owner: 'owner', data: { address: 'https://exemplo.com', summary: '4 min. Pouca água e muita luz' } }),
  item('livro', 'parcel', 'Livro', { owner: 'owner', day: inDays(-1), doneAt: yesterday(15) }),
  item('fone', 'parcel', 'Fone de ouvido', { owner: 'owner', day: inDays(4) }),
  item('tenis', 'parcel', 'Tênis do Théo', { owner: 'owner', day: inDays(1), data: { last_state: 'Saiu de Curitiba' } }),
  ...many(4, (at) => item(`cuidado-${at}`, 'upkeep', `Cuidado ${at + 1}`)),
  item('filtro', 'upkeep', 'Filtro de água', { day: inDays(21) }),
  item('revisao', 'upkeep', 'Revisão do carro', { data: { of: 'car', km: 40_000, km_now: 39_600 } }),
  item('ler', 'habit', 'Ler antes de dormir', { owner: 'owner', data: { per_week: 7, marks: [0, 1, 2, 3, 4].map(ofWeek) } }),
  item('caminhar', 'habit', 'Caminhar', { owner: 'owner', data: { per_week: 5, marks: [0, 1, 2].map(ofWeek) } }),
  meal('Frango com arroz', ['Arroz', 'Frango', 'Tomate'], 1),
  meal('Sopa de legumes', ['Cenoura', 'Ovos'], 2),
  expense('Contas de novembro', 367_820, 'Mercado', monthStart(1)),
  expense('Material da casa', 89_000, 'Casa', monthStart()),
  expense('Supermercado', 117_150, 'Mercado', monthStart()),
  expense('Restaurante', 43_680, 'Comer fora', monthStart()),
  expense('Farmácia', 37_500, 'Saúde', monthStart()),
  expense('Corridas', 33_240, 'Transporte', monthStart()),
  expense('Combustível', 18_000, 'Transporte', inDays(-1), 'voice'),
  expense('Padaria Central', 3_250, 'Mercado', inDays(0), 'photo'),
  item('luz', 'bill', 'Luz', { day: inDays(0), data: { amount: money(21_490), pay_code: '00020126-luz' } }),
  item('internet', 'bill', 'Internet', { day: inDays(3), data: { amount: money(11_990), pay_code: '00020126-internet' } }),
  item('escola-conta', 'bill', 'Escola do Théo', { day: inDays(14), data: { amount: money(98_000), pay_code: '00020126-escola' } }),
  subscription('Revista digital', 2_490, inDays(-100)),
  subscription('Música', 2_190),
  subscription('Vídeo', 5_590),
  subscription('Nuvem', 990),
  subscription('Academia', 3_500),
  subscription('Jogos', 700),
  medicine('vitamina', 'Vitamina D', '1 cápsula', ['12:00'], { until: `${new Date().getFullYear() + 1}-01-10` }),
  medicine('losartana', 'Losartana', '1 comprimido', ['07:30', '19:30'], { marks: [`${inDays(0)} 07:30`] }),
  item('dentista-consulta', 'appointment', 'Dentista', { day: inDays(0), dueAt: at(14, 0), data: { where: 'Rua Augusta, 900', bring: 'Leve a carteirinha do plano.' } }),
  ...[128, 134, 131, 126, 129, 122, 124].map((value, index) =>
    item(`pressao-${index}`, 'health', index === 6 ? '12 por 8' : String(value), { day: inDays(index - 6), dueAt: index === 6 ? at(7, 0) : undefined, data: { measure: 'pressão', value } }),
  ),
  item('sono', 'health', 'Dormiu mal, acordou às 4:00', { day: inDays(-2) }),
  item('cabeca', 'health', 'Dor de cabeça leve à tarde', { day: inDays(-1) }),
]

type Change = ListChange & { kind: string; list: string; before?: Item }

const past = (what: ListChange['what'], title: string, at: number, by: string, before?: Item): Change => ({
  id: `Compras-${title}`,
  kind: 'entry',
  list: 'Compras',
  title,
  what,
  at,
  by,
  latest: true,
  before,
})

export class DemoThings {
  #items: Item[]
  /** The newest first. */
  #changes: Change[]

  constructor(filled: boolean) {
    this.#items = filled ? drawn() : []
    this.#changes = filled
      ? [
          past('done', 'Leite', Date.now(), 'Caio', entry('Compras', 'Leite')),
          past('added', 'Tomate', at(9, 20), 'Dora'),
          past('removed', 'Açúcar', yesterday(18), 'Marina', entry('Compras', 'Açúcar')),
        ]
      : []
  }

  has(id: string): boolean {
    return this.#items.some((one) => one.id === id) || this.#changes.some((one) => one.id === id)
  }

  list({ kind, list, text, done, page = 0 }: Extract<ItemQuestion, { type: 'items' }>): Item[] {
    const words = text?.toLowerCase()
    return this.#items
      .filter(
        (one) =>
          (kind === undefined || one.kind === kind) &&
          (list === undefined || one.list.toLowerCase() === list.toLowerCase()) &&
          (done === undefined || (one.doneAt !== undefined) === done) &&
          (words === undefined || `${one.title} ${one.text}`.toLowerCase().includes(words)),
      )
      .toReversed()
      .toSorted((a, b) => (a.day ?? '~').localeCompare(b.day ?? '~'))
      .slice(page * PAGE, (page + 1) * PAGE)
  }

  answer(question: Exclude<ItemQuestion, { type: 'items' | 'moveItem' | 'startItem' | 'itemHistory' | 'revealItemField' | 'quiet' | 'offering' | 'answerOffer' }>): Item | Money | KindCount[] | ListChange[] | undefined {
    switch (question.type) {
      case 'saveItem':
        return this.#save(question.item)
      case 'finishItem':
        this.#finish(question.id, question.done, question.at)
        return
      case 'removeItem':
        this.#write(question.id, undefined, 'removed')
        return
      case 'undoItem':
        this.#undo(question.id)
        return
      case 'money':
        return this.#money(question.month)
      case 'itemLists':
        return this.#counts()
      case 'itemChanges':
        return this.#changes.filter((one) => one.kind === question.kind && one.list.toLowerCase() === question.list.toLowerCase())
      case 'changeList':
        for (const one of this.#items.filter((item) => item.list === question.list)) {
          const to = question.to ?? one.list
          this.#write(
            one.id,
            question.remove ? undefined : { ...one, list: to, title: one.kind === 'list' ? to : one.title, owner: question.everybody === undefined ? one.owner : question.everybody ? undefined : 'owner' },
            question.remove ? 'removed' : 'changed',
          )
        }
    }
  }

  #write(id: string, next: Item | undefined, what: ListChange['what']): void {
    const before = this.#items.find((one) => one.id === id)
    const one = next ?? before
    if (!one) throw new Refusal('invalid')
    for (const change of this.#changes) if (change.id === id) change.latest = false
    this.#changes = [{ id, kind: one.kind, list: one.list, title: one.title, what, at: Date.now(), by: 'Marina', latest: true, before }, ...this.#changes]
    if (!next) this.#items = without(this.#items, id)
    else this.#items = replaced(this.#items, next)
  }

  #undo(id: string): void {
    const change = this.#changes.find((one) => one.id === id)
    if (!change) throw new Refusal('invalid')
    this.#changes = this.#changes.filter((one) => one !== change)
    const previous = this.#changes.find((one) => one.id === id)
    if (previous) previous.latest = true
    this.#items = change.before ? replaced(this.#items, change.before) : without(this.#items, id)
  }

  #save(input: Extract<ItemQuestion, { type: 'saveItem' }>['item']): Item {
    const known = this.#items.find((one) => one.id === input.id)
    const id = input.id ?? newId()
    const data = { ...known?.data, ...input.data }
    for (const [name, value] of Object.entries(data)) if (value === null) delete data[name]
    const next: Item = {
      ...(known ?? item(id, input.kind ?? 'reminder', '', { owner: 'owner', madeBy: 'Marina' })),
      ...(input.title !== undefined && { title: input.title }),
      ...(input.list !== undefined && { list: input.list }),
      ...(input.date !== undefined && { day: input.date.slice(0, 10) || undefined }),
      ...(input.everybody !== undefined && { owner: input.everybody ? undefined : 'owner' }),
      ...(input.insist !== undefined && { insist: input.insist }),
      data,
      version: (known?.version ?? 0) + 1,
    }
    if (!known && next.day === undefined && (next.kind === 'expense' || next.kind === 'health')) next.day = inDays(0)
    this.#write(id, next, known ? 'changed' : 'added')
    return next
  }

  #finish(id: string, done: boolean, time?: string): void {
    const one = this.#items.find((item) => item.id === id)
    if (!one) throw new Refusal('invalid')
    const marks = (one.data.marks as string[] | undefined) ?? []
    if (one.kind === 'habit' || one.kind === 'medicine') {
      const mark = time ? `${inDays(0)} ${time}` : inDays(0)
      const kept = marks.filter((other) => other !== mark)
      this.#write(id, { ...one, data: { ...one.data, marks: done ? [...kept, mark] : kept } }, done ? 'done' : 'undone')
    } else {
      this.#write(id, { ...one, doneAt: done ? Date.now() : undefined }, done ? 'done' : 'undone')
    }
  }

  #money(month: string): Money {
    const [year, number] = month.split('-').map(Number)
    const before = dateOf(new Date(year!, number! - 2, 1).getTime()).slice(0, 7)
    const spent = this.#items.filter((one) => one.kind === 'expense')
    const months = new Map<string, MoneyMonth & { by: Map<string, number> }>()
    for (const one of spent) {
      const of = one.day!.slice(0, 7)
      if (of !== month && of !== before) continue
      const amount = one.data.amount as { cents: number; currency: string }
      const sum = months.get(amount.currency) ?? { currency: amount.currency, total: 0, before: 0, categories: [], by: new Map<string, number>() }
      months.set(amount.currency, sum)
      if (of === before) sum.before += amount.cents
      else {
        sum.total += amount.cents
        const category = (one.data.category as string | undefined) ?? ''
        sum.by.set(category, (sum.by.get(category) ?? 0) + amount.cents)
      }
    }
    const paid = this.#items.filter((one) => one.kind === 'subscription')
    const cents = (one: Item) => (one.data.amount as { cents: number }).cents
    const old = dateOf(Date.now() - 90 * DAY)
    return {
      months: [...months.values()].map(({ by, ...sum }) => ({ ...sum, categories: [...by].toSorted((a, b) => b[1] - a[1]) })),
      last: spent
        .filter((one) => one.day!.startsWith(month))
        .toReversed()
        .toSorted((a, b) => b.day!.localeCompare(a.day!))
        .slice(0, 2),
      subscriptions:
        paid.length === 0
          ? []
          : [
              {
                currency: 'BRL',
                monthly: paid.reduce((all, one) => all + cents(one), 0),
                count: paid.length,
                unused: paid.filter((one) => (one.data.used as string) < old).length,
              },
            ],
    }
  }

  #counts(): KindCount[] {
    const counts = new Map<string, KindCount>()
    for (const one of this.#items) {
      const key = `${one.kind} ${one.list}`
      const count = counts.get(key) ?? { kind: one.kind, list: one.list, open: 0, total: 0, everybody: false }
      counts.set(key, count)
      count.total += 1
      if (one.doneAt === undefined) count.open += 1
      if (one.owner === undefined) count.everybody = true
    }
    // The lists of the person come in the order the drawing has them.
    return [...counts.values()]
  }
}
