/** A flow as a path: its steps and the ways between them. A way only leads to a later step, by
 * position, so everything here reads the steps once, from the first. */
import type { FlowRun, PathStep, Way } from '../lib/protocol'

/** The most ways out of a step. */
export const MOST_WAYS = 3

/** A step with every way written out, as it is changed on screen. */
export type Step = PathStep & { ways: Way[] }

/** Where a step leads when nothing is said: to the one after it. */
export const nextInLine = (position: number, count: number): Way[] => (position + 1 < count ? [{ to: position + 1 }] : [])

export const spelled = (steps: PathStep[]): Step[] =>
  steps.map((step, position) => ({ ...step, ways: step.ways ?? nextInLine(position, steps.length) }))

/** As it is sent: a plain line says nothing of its ways, and one way alone says no "if". */
export function written(steps: Step[]): PathStep[] {
  return steps.map(({ ways, ...step }, position) => {
    const kept: Way[] = ways.length > 1 ? ways : ways.map(({ to }) => ({ to }))
    const line = nextInLine(position, steps.length)
    const plain = kept.length === line.length && kept.every((way, index) => way.to === line[index]?.to && way.if === undefined)
    return plain ? step : { ...step, ways: kept }
  })
}

/** How far each step is from the start, by the longest way there, so that ways meet after all of them. */
export function columnsOf(steps: { ways: Way[] }[]): number[] {
  const columns = steps.map(() => 0)
  steps.forEach((step, position) => {
    for (const { to } of step.ways) columns[to] = Math.max(columns[to] ?? 0, columns[position]! + 1)
  })
  return columns
}

/** The column the run is at, and how many there are, both counted from 1. */
export function progressOf({ steps, step }: FlowRun): [at: number, of: number] {
  const columns = columnsOf(steps)
  return [(columns[step] ?? 0) + 1, Math.max(...columns) + 1]
}

/** The ways the person has to choose from now: a step of theirs, or one whose bot ran and did not say. */
export function choicesOf(run: FlowRun): Way[] {
  const step = run.steps[run.step]
  if (!run.waiting || !step || step.ways.length < 2) return []
  return step.agentId === undefined || step.tookMs !== undefined ? step.ways : []
}

/** Every way that leads at or past `from` moves by `by`. */
const shifted = (ways: Way[], from: number, by: number): Way[] => ways.map((way) => (way.to >= from ? { ...way, to: way.to + by } : way))

/** Makes room at `position`, with every way still leading where it did. */
const opened = (steps: Step[], position: number): Step[] => steps.map((step) => ({ ...step, ways: shifted(step.ways, position, 1) }))

/** Puts a step between `after` and wherever it led. */
export function addStep(steps: Step[], after: number, step: PathStep): Step[] {
  const position = after + 1
  const next = opened(steps, position)
  const before = next[after]!
  const ways = before.ways.length > 0 ? before.ways : []
  next[after] = { ...before, ways: [{ to: position }] }
  next.splice(position, 0, { ...step, ways })
  return next
}

/** One way more out of `from`, to a new step that goes on where the first of them does. */
export function addWay(steps: Step[], from: number, step: PathStep): Step[] {
  const ways = steps[from]!.ways
  if (ways.length === 0) return addStep(steps, from, step)
  const position = Math.max(...ways.map((way) => way.to)) + 1
  const next = opened(steps, position)
  const onward = next[ways[0]!.to]!.ways.filter((way) => way.to > position)
  next[from] = { ...next[from]!, ways: [...next[from]!.ways, { to: position }] }
  next.splice(position, 0, { ...step, ways: onward.map((way) => ({ ...way })) })
  return next
}

/** Takes a step out: whoever led to it leads where it did. */
export function removeStep(steps: Step[], gone: number): Step[] {
  const onward = steps[gone]!.ways
  const around = (ways: Way[]): Way[] => {
    const led = ways.flatMap((way) => {
      if (way.to !== gone) return [way]
      if (onward.length === 1) return [{ ...way, to: onward[0]!.to }]
      return ways.length === 1 ? onward : []
    })
    const once = led.filter((way, index) => led.findIndex((other) => other.to === way.to) === index)
    return shifted(once.slice(0, MOST_WAYS), gone + 1, -1)
  }
  return steps.filter((_, position) => position !== gone).map((step) => ({ ...step, ways: around(step.ways) }))
}

/** Changes what two steps do, leaving the ways where they are. */
export function swapSteps(steps: Step[], a: number, b: number): Step[] {
  return steps.map((step, position) => (position === a ? { ...steps[b]!, ways: step.ways } : position === b ? { ...steps[a]!, ways: step.ways } : step))
}

/** Takes a way out, with the steps that only it led to. */
export function removeWay(steps: Step[], from: number, at: number): Step[] {
  let next = steps.map((step, position) => (position === from ? { ...step, ways: step.ways.filter((_, index) => index !== at) } : step))
  for (;;) {
    const reached = new Set([0, ...next.flatMap((step) => step.ways.map((way) => way.to))])
    const lost = next.findIndex((_, position) => !reached.has(position))
    if (lost < 0) return next
    next = removeStep(next, lost)
  }
}
