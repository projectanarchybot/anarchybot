import { tick } from 'svelte'
import { speakPages } from './page-texts'

const rest: (() => Promise<unknown>)[] = []
/** The parts the screen asked for and has not got yet. */
const coming = new Set<Promise<unknown>>()

/** Downloads a part once, after the words it says. */
function once<T>(load: () => Promise<T>): () => Promise<T> {
  let loading: Promise<T> | undefined
  return () => (loading ??= speakPages().then(load))
}

/** Counts the part among what is coming while whoever asked for it waits. */
function wanted<T>(bring: () => Promise<T>): () => Promise<T> {
  return () => {
    const part = bring()
    coming.add(part)
    const came = () => coming.delete(part)
    void part.then(came, came)
    return part
  }
}

/** A part of the screen that is downloaded once, when first wanted, after the words it says. */
export function lazy<T>(load: () => Promise<T>): () => Promise<T> {
  return wanted(once(load))
}

/** One that most people end up opening: it comes when the page has nothing else to do, or when wanted before that. */
export function later<T>(load: () => Promise<T>): () => Promise<T> {
  const bring = once(load)
  rest.push(bring)
  return wanted(bring)
}

/** Resolves once everything the screen asked for is on it. */
export async function arrived(): Promise<void> {
  do {
    await Promise.allSettled(coming)
    await tick()
  } while (coming.size > 0)
}

/**
 * One part at a time, and always behind what the screen asks for: all of them at once, close to two hundred files, kept
 * what the person was waiting for eight seconds away on a slow computer.
 */
async function bringRest(): Promise<void> {
  for (const part of [...rest]) {
    await arrived()
    // Whoever opens one that did not come is told so there.
    await part().catch(() => {})
  }
}

export function fetchRest(): void {
  const fetch = () => void bringRest()
  // Safari has no idle callback.
  if ('requestIdleCallback' in window) requestIdleCallback(fetch)
  else setTimeout(fetch, 1000)
}
