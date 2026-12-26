/**
 * The last errors the person was shown, for them to take along when they tell of a problem: what
 * sort each was and its code, never its message.
 */
import { Refusal, type Reason } from './protocol'
import { remembered } from './storage'

export type Problem = { at: number; reason: Reason; code?: string }

const KEY = 'anarchy.problems'
const KEPT = 10
/** An error is said again each time it is drawn, and counts once. */
const noted = new WeakSet<Refusal>()
let list: Problem[] | undefined

export function problems(): Problem[] {
  try {
    return (list ??= JSON.parse(remembered.read(KEY) ?? '[]') as Problem[])
  } catch {
    return (list = [])
  }
}

export function noteProblem(error: unknown, at = Date.now()): void {
  if (!(error instanceof Refusal) || noted.has(error)) return
  noted.add(error)
  const { reason, code } = error
  list = [...problems(), { at, reason, code }].slice(-KEPT)
  remembered.write(KEY, JSON.stringify(list))
}
