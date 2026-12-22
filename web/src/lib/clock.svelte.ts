import { createSubscriber } from 'svelte/reactivity'

const tick = createSubscriber((update) => {
  const timer = setInterval(update, 500)
  return () => clearInterval(timer)
})

/** The current time, kept up to date while something on screen reads it. */
export function now(): number {
  tick()
  return Date.now()
}
