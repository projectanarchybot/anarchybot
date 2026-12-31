import { tongueOf } from '../lib/tongue'
import { t } from '../lib/texts'
import type services from '../lib/words/pages/services-pt'
import type shop from '../lib/words/pages/shop-pt'

export type ShopWords = typeof shop
/** Of each service by its key: what it is for, two sentences about it and three things to ask for. */
export type ServiceWords = typeof services

/** Both read once `speakShop` is done. */
export let s: ShopWords
export let said: Record<string, string[]>

export async function speakShop(): Promise<void> {
  const [words, of] = await {
    pt: () => Promise.all([import('../lib/words/pages/shop-pt'), import('../lib/words/pages/services-pt')]),
    en: () => Promise.all([import('../lib/words/pages/shop-en'), import('../lib/words/pages/services-en')]),
    es: () => Promise.all([import('../lib/words/pages/shop-es'), import('../lib/words/pages/services-es')]),
  }[tongueOf(t.language)]()
  s = words.default
  said = of.default
}
