/** How each skill of our own is drawn in the store, here and in the apps of a telephone. */
import type { AgentColor, SkillIcon } from '../lib/protocol'
import type { IconSource } from '../ui/icons'
import { more } from '../ui/moreIcons'

/** The drawing of each in the store, its colour, and the mark it keeps once added. */
export const LOOKS: Record<string, [IconSource, AgentColor, SkillIcon]> = {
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
