/**
 * The kinds of things as the screen shows them, once: what draws each and what its form asks. A
 * kind of the server costs a line here and its words, never a component of its own.
 */
import type { IconSource } from '../ui/icons'
import { more } from '../ui/moreIcons'

export type Tone = 'field' | 'blue' | 'orange' | 'violet' | 'red' | 'green' | 'pink' | 'yellow'

type FieldName =
  | 'amount'
  | 'category'
  | 'pay_code'
  | 'payee'
  | 'every'
  | 'how_to_cancel'
  | 'used'
  | 'dose'
  | 'times'
  | 'until'
  | 'where'
  | 'bring'
  | 'measure'
  | 'value'
  | 'quantity'
  | 'per_week'
  | 'phones'
  | 'birthday'
  | 'how_known'
  | 'address'
  | 'summary'
  | 'code'
  | 'carrier'
  | 'last_state'
  | 'km'

export type FormField = {
  name: FieldName
  type: 'text' | 'number' | 'money' | 'date' | 'times' | 'texts' | 'category' | 'every'
  needed?: true
}

export type ScreenKind = {
  icon: IconSource
  tone: Tone
  fields: FormField[]
  /** Its form asks for a day, under this name in the words. */
  day?: 'when' | 'due'
  /** It is told again until marked, when the person says so. */
  insists?: true
  /** A bot can call at its time, when the person says so. */
  rings?: true
}

const text = (name: FieldName): FormField => ({ name, type: 'text' })
const amount: FormField = { name: 'amount', type: 'money', needed: true }

export const SCREEN_KINDS = {
  expense: { icon: 'wallet', tone: 'green', day: 'when', fields: [amount, { name: 'category', type: 'category' }] },
  bill: { icon: more.receipt, tone: 'orange', day: 'due', fields: [amount, text('pay_code'), text('payee')] },
  subscription: {
    icon: more.repeat,
    tone: 'violet',
    day: 'due',
    fields: [amount, { name: 'every', type: 'every', needed: true }, { name: 'used', type: 'date' }, text('how_to_cancel')],
  },
  medicine: {
    icon: more.pill,
    tone: 'red',
    insists: true,
    fields: [text('dose'), { name: 'times', type: 'times', needed: true }, { name: 'until', type: 'date' }],
  },
  appointment: { icon: 'calendar', tone: 'red', day: 'when', fields: [text('where'), text('bring')] },
  health: { icon: more.notebookPen, tone: 'field', day: 'when', fields: [text('measure'), { name: 'value', type: 'number' }] },
  entry: { icon: 'shoppingBasket', tone: 'violet', fields: [text('quantity')] },
  reminder: { icon: more.bell, tone: 'blue', day: 'when', rings: true, fields: [] },
  contact: {
    icon: more.contact,
    tone: 'blue',
    fields: [{ name: 'phones', type: 'texts' }, text('how_known'), { name: 'birthday', type: 'date' }],
  },
  bookmark: { icon: more.bookmark, tone: 'orange', fields: [text('address'), text('summary')] },
  parcel: { icon: more.package, tone: 'yellow', day: 'when', fields: [text('code'), text('carrier'), text('last_state')] },
  upkeep: { icon: more.wrench, tone: 'green', day: 'when', fields: [{ name: 'km', type: 'number' }] },
  habit: { icon: more.repeat, tone: 'red', fields: [{ name: 'per_week', type: 'number', needed: true }] },
} satisfies Record<string, ScreenKind>

export type KindName = keyof typeof SCREEN_KINDS

export const isKind = (kind: string): kind is KindName => kind in SCREEN_KINDS

/** The drawing of a kind, or a plain one for what has no screen of its own, such as a task. */
export const lookOf = (kind: string): Pick<ScreenKind, 'icon' | 'tone'> =>
  isKind(kind) ? SCREEN_KINDS[kind] : { icon: 'squareKanban', tone: 'field' }

/** The lists that come ready, in the order they are shown. */
export const READY_KINDS = ['contact', 'bookmark', 'parcel', 'upkeep', 'habit'] as const satisfies readonly KindName[]
export type ReadyKind = (typeof READY_KINDS)[number]
