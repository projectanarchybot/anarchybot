/** The skills of our own that the store gives: what each says is with the words, by language. */
import { tongueOf } from '../lib/tongue'
import { plain } from '../lib/mention'
import { t } from '../lib/page-texts'
import type { AgentColor, SkillCard, SkillDraft, SkillIcon } from '../lib/protocol'
import type { IconSource } from '../ui/icons'
import { more } from '../ui/moreIcons'
import { emptyDraft } from './drafts'

/** The drawing of each in the store, its colour, and the mark it keeps once added. */
const LOOKS: Record<string, [IconSource, AgentColor, SkillIcon]> = {
  'morning-summary': ['calendar', 'orange', 'sparkle'],
  'compare-before-buying': ['search', 'blue', 'globe'],
  'forgotten-subscriptions': ['wallet', 'green', 'sparkle'],
  'meeting-agreements': ['users', 'violet', 'book'],
  'write-my-way': ['pencil', 'pink', 'palette'],
  trip: [more.luggage, 'blue', 'globe'],
  'week-menu': ['shoppingBasket', 'green', 'sparkle'],
  study: ['bookOpen', 'violet', 'book'],
  contract: [more.scale, 'yellow', 'shield'],
  'answer-customer': ['messageCircle', 'blue', 'sparkle'],
  'cash-day': [more.receipt, 'green', 'sparkle'],
  receipts: ['folder', 'yellow', 'book'],
  'doctor-visit': ['heartPulse', 'pink', 'book'],
  'formal-letter': [more.fileText, 'violet', 'book'],
  cv: [more.user, 'blue', 'rocket'],
  party: [more.gift, 'pink', 'sparkle'],
  parcel: [more.package, 'orange', 'globe'],
  'house-care': ['house', 'orange', 'sparkle'],
  'explain-document': [more.eye, 'yellow', 'book'],
  'scam-check': ['shield', 'orange', 'shield'],
}

export type StoreSkill = { key: string; name: string; about: string; text: string; icon: IconSource; tone: AgentColor; mark: SkillIcon }

/** Read in the language of the screen. */
export async function storeSkills(): Promise<StoreSkill[]> {
  const words = await {
    pt: () => import('../lib/words/pages/store-skills-pt.json'),
    en: () => import('../lib/words/pages/store-skills-en.json'),
    es: () => import('../lib/words/pages/store-skills-es.json'),
  }[tongueOf(t.language)]()
  return words.default.map((one) => {
    const [icon, tone, mark] = LOOKS[one.key]!
    return { ...one, icon, tone, mark }
  })
}

/** The one of the team that came from this one of the store, by its name. */
export const keptOf = (skill: StoreSkill, kept: SkillCard[]): SkillCard | undefined => kept.find((one) => plain(one.name) === plain(skill.name))

export const draftFromStore = ({ name, about, text, tone, mark }: StoreSkill, id: string, agentIds: string[]): SkillDraft => ({
  ...emptyDraft(id, tone),
  name,
  about,
  text,
  icon: mark,
  agentIds,
})
