import { why } from './refusal'

/**
 * Asks again whenever the question changes, and keeps only the answer to the latest one. Without a
 * question there is no answer. Called while a component is being made.
 */
export function latest<T>(question: () => (() => Promise<T>) | undefined, waitMs = 0) {
  let value = $state.raw<T>()
  let failure = $state<string>()

  $effect(() => {
    const ask = question()
    failure = undefined
    if (!ask) {
      value = undefined
      return
    }
    let outdated = false
    const timer = setTimeout(() => {
      void ask().then(
        (answer) => {
          if (!outdated) value = answer
        },
        (error: unknown) => {
          if (!outdated) failure = why(error)
        },
      )
    }, waitMs)
    return () => {
      outdated = true
      clearTimeout(timer)
    }
  })

  return {
    get value() {
      return value
    },
    get failure() {
      return failure
    },
  }
}
