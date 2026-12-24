/** The settings of this browser that the search changes, without a bot. */
import { plain } from '../lib/mention'
import { t } from '../lib/page-texts'
import type { Look } from '../lib/protocol'

/** Shorter than this, a word typed is still one looked for in the conversations. */
const LEAST = 4
const SIZES: Look['letters'][] = ['normal', 'large', 'larger']

export type Offer = { setting: 'theme' | 'letters' | 'mode'; before: string; after: string }

export function offersFor(typed: string, look: Pick<Look, 'theme' | 'letters'>, advanced: boolean): Offer[] {
  const wanted = plain(typed.trim())
  if (wanted.length < LEAST) return []
  const sought = (key: string) => t.adjust.sought[key]!.some((phrase) => phrase.startsWith(wanted))
  const offers: Offer[] = []
  const theme = (after: Look['theme']) => after !== look.theme && offers.push({ setting: 'theme', before: look.theme, after })
  if (sought('theme') || sought('dark')) theme('dark')
  if (sought('theme') || sought('light')) theme('light')
  if (sought('letters')) {
    // The next size up, and back to the normal one from the largest.
    const after = SIZES[(SIZES.indexOf(look.letters) + 1) % SIZES.length]!
    offers.push({ setting: 'letters', before: look.letters, after })
  }
  const mode = advanced ? 'complete' : 'simple'
  for (const after of ['simple', 'complete']) {
    if (after !== mode && sought(after)) offers.push({ setting: 'mode', before: mode, after })
  }
  return offers
}
