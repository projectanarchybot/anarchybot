/** What money goes to, as the drawings colour it. Any other word a person or a bot writes is kept as it is. */
import type { IconSource } from '../ui/icons'
import { more } from '../ui/moreIcons'
import type { Tone } from './kinds'

export const CATEGORIES = ['market', 'home', 'transport', 'eating', 'health'] as const
export type Category = (typeof CATEGORIES)[number]

const CATEGORY_LOOKS: Record<Category, { icon: IconSource; tone: Tone }> = {
  market: { icon: more.shoppingCart, tone: 'blue' },
  home: { icon: 'house', tone: 'violet' },
  transport: { icon: more.car, tone: 'orange' },
  eating: { icon: more.utensils, tone: 'green' },
  health: { icon: 'heartPulse', tone: 'red' },
}

/** The names each one is written under, in the languages of the screen. */
const NAMES: Record<Category, string[]> = {
  market: ['mercado', 'groceries', 'súper', 'super', 'supermercado'],
  home: ['casa', 'home', 'hogar'],
  transport: ['transporte', 'transport'],
  eating: ['comer fora', 'eating out', 'comer fuera'],
  health: ['saúde', 'saude', 'health', 'salud'],
}

export const categoryOf = (written: string): Category | undefined =>
  CATEGORIES.find((one) => NAMES[one].includes(written.trim().toLowerCase()))

export const lookOfCategory = (written: string): { icon: IconSource; tone: Tone } => {
  const known = categoryOf(written)
  return known ? CATEGORY_LOOKS[known] : { icon: 'wallet', tone: 'field' }
}
