type Flushable = { flush(): void }

const waiting = new Set<Flushable>()

/** Text can arrive hundreds of times a second. Each view is drawn at most once per frame. */
export function onNextFrame(view: Flushable): void {
  if (waiting.size === 0) requestAnimationFrame(flushAll)
  waiting.add(view)
}

function flushAll(): void {
  const views = [...waiting]
  waiting.clear()
  for (const view of views) view.flush()
}
