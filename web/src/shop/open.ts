import { speakReady } from '../ready/words'
import { speakShop } from './words'

/** The store, with its words and those of the ready things. */
export async function openShop() {
  const [page] = await Promise.all([import('./ShopPage.svelte'), speakReady(), speakShop()])
  return page
}

/** The card of a service a bot offers in a conversation. */
export async function openOffer() {
  const [card] = await Promise.all([import('./ServiceOfferCard.svelte'), speakShop()])
  return card
}
