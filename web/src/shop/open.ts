import { speakReady } from '../ready/words'
import { speakShop } from './words'

/** The store, with its words and those of the ready things. */
export async function openShop() {
  const [page] = await Promise.all([import('./ShopPage.svelte'), speakReady(), speakShop()])
  return page
}
