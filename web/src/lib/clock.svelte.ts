import { createSubscriber } from 'svelte/reactivity'

const every = (ms: number) =>
  createSubscriber((update) => {
    const timer = setInterval(update, ms)
    return () => clearInterval(timer)
  })

const tick = every(500)
const slowTick = every(15_000)

/** The current time, kept up to date while something on screen reads it. */
export function now(): number {
  tick()
  return Date.now()
}

/** The current time, for what changes only after minutes. */
export function roughNow(): number {
  slowTick()
  return Date.now()
}
