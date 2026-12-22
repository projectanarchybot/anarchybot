import { speakPages } from './page-texts'

/** A part of the screen that is downloaded once, when first wanted, after the words it says. */
export function lazy<T>(load: () => Promise<T>): () => Promise<T> {
  let loading: Promise<T> | undefined
  return () => (loading ??= speakPages().then(load))
}

const rest: { part: () => Promise<unknown>; advanced: boolean }[] = []

/**
 * One that most people end up opening: it comes when the page has nothing else to do, or when wanted before that.
 * An `advanced` one is not brought to the simple screens, which do not offer it.
 */
export function later<T>(load: () => Promise<T>, advanced = false): () => Promise<T> {
  const part = lazy(load)
  rest.push({ part, advanced })
  return part
}

export function fetchRest(everything: boolean): void {
  const fetch = () => void Promise.all(rest.filter((one) => everything || !one.advanced).map(({ part }) => part()))
  // Safari has no idle callback.
  if ('requestIdleCallback' in window) requestIdleCallback(fetch)
  else setTimeout(fetch, 1000)
}
