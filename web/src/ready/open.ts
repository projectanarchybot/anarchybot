import { speakReady } from './words'

/** The page of the ready things, with its words. */
export async function openReady() {
  const [page] = await Promise.all([import('./ReadyPage.svelte'), speakReady()])
  return page
}
