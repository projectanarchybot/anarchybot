/** A part of the screen that is downloaded once, when first wanted. */
export function lazy<T>(load: () => Promise<T>): () => Promise<T> {
  let loading: Promise<T> | undefined
  return () => (loading ??= load())
}

const rest: (() => Promise<unknown>)[] = []

/** One that most people end up opening: it comes when the page has nothing else to do, or when wanted before that. */
export function later<T>(load: () => Promise<T>): () => Promise<T> {
  const part = lazy(load)
  rest.push(part)
  return part
}

export function fetchRest(): void {
  const fetch = () => void Promise.all(rest.map((part) => part()))
  // Safari has no idle callback.
  if ('requestIdleCallback' in window) requestIdleCallback(fetch)
  else setTimeout(fetch, 1000)
}
