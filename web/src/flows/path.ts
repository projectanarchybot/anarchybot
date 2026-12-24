/** A flow as a path: its steps and the ways between them. A way only leads to a later step, by
 * position, so everything here reads the steps once, from the first. Going back is apart from the
 * ways: a step says to which earlier one it may send what is wrong. */
import type { FlowRun, PathStep, Way } from '../lib/protocol'

/** The most ways to choose between out of a step. */
export const MOST_CHOICES = 3
/** The most steps that begin at once. */
export const MOST_AT_ONCE = 5

/** Whether the ways out of a step are one to choose between, and not all taken at once. */
export const chooses = (ways: Way[]): boolean => ways.length > 1 && ways.some((way) => way.if !== undefined)

/** A step with every way written out, as it is changed on screen. */
export type Step = PathStep & { ways: Way[] }

/** Where a step leads when nothing is said: to the one after it. */
export const nextInLine = (position: number, count: number): Way[] => (position + 1 < count ? [{ to: position + 1 }] : [])

export const spelled = (steps: PathStep[]): Step[] =>
  steps.map((step, position) => ({ ...step, ways: step.ways ?? nextInLine(position, steps.length) }))

/** The steps a path goes through before it reaches `step`. */
export function before(steps: { ways: Way[] }[], step: number): Set<number> {
  const found = new Set([step])
  for (let position = step - 1; position >= 0; position -= 1) {
    if (steps[position]!.ways.some((way) => found.has(way.to))) found.add(position)
  }
  found.delete(step)
  return found
}

/** Where a step may send back to: the steps of bots it comes after. A step of the person sends nothing back. */
export function goesBackTo(steps: Step[], from: number): number[] {
  if (steps[from]?.agentId === undefined) return []
  return [...before(steps, from)].filter((to) => steps[to]!.agentId !== undefined).sort((a, b) => a - b)
}

/** Without what a change left with no place: the time and the going back of a step of the person, and
 * a going back to a step it no longer comes after. */
function fitting(steps: Step[], position: number): PathStep {
  const { ways: _, back, deadline, ...step } = steps[position]!
  if (step.agentId === undefined) return step
  return { ...step, ...(back && goesBackTo(steps, position).includes(back.to) && { back }), ...(deadline && { deadline }) }
}

/** As it is sent: a plain line says nothing of its ways, and one way alone says no "if". */
export function written(steps: Step[]): PathStep[] {
  return steps.map(({ ways }, position) => {
    const step = fitting(steps, position)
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

/** The ways the person has to choose from now: a step of theirs, or one whose bot ran and did not
 * say. With steps at once there may be more than one request: `task` is what this one asks about. */
export function choicesOf(run: FlowRun, task?: string): Way[] {
  const step = run.steps.find((one) => one.state === 'waiting' && chooses(one.ways) && (task === undefined || one.task === task))
  if (!run.waiting || !step) return []
  return step.agentId === undefined || step.tookMs !== undefined ? step.ways : []
}

/** Every way that leads at or past `from` moves by `by`. */
const shifted = (ways: Way[], from: number, by: number): Way[] => ways.map((way) => (way.to >= from ? { ...way, to: way.to + by } : way))

/** The step with where it goes back to moved by `moved`, or with no going back where that says nothing. */
function sending(step: Step, moved: (to: number) => number | undefined): Step {
  const { back, ...rest } = step
  const to = back && moved(back.to)
  return back && to !== undefined ? { ...rest, back: { ...back, to } } : rest
}

/** Makes room at `position`, with every way still leading where it did. */
const opened = (steps: Step[], position: number): Step[] =>
  steps.map((step) => sending({ ...step, ways: shifted(step.ways, position, 1) }, (to) => (to >= position ? to + 1 : to)))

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

/** Whether one more may work at once with the step at `index`: it comes after some step, and
 * neither that nor this one is a place where one way is chosen. */
export function canBeside(steps: Step[], index: number): boolean {
  if (chooses(steps[index]!.ways)) return false
  const leading = steps.filter((step) => step.ways.some((way) => way.to === index))
  return leading.length > 0 && leading.every((step) => !chooses(step.ways) && step.ways.length < MOST_AT_ONCE)
}

/** One more to work at once with the step at `index`: after the same steps, and leading where it does. */
export function addBeside(steps: Step[], index: number, step: PathStep): Step[] {
  const position = index + 1
  const next = opened(steps, position)
  next.splice(position, 0, { ...step, ways: next[index]!.ways.map((way) => ({ ...way })) })
  return next.map((one, at) => (at < index && one.ways.some((way) => way.to === index) ? { ...one, ways: [...one.ways, { to: position }] } : one))
}

/** One way more out of `from`, to a new step that goes on where the first of them does. */
export function addWay(steps: Step[], from: number, step: PathStep): Step[] {
  const ways = steps[from]!.ways
  if (ways.length === 0) return addStep(steps, from, step)
  const position = Math.max(...ways.map((way) => way.to)) + 1
  const next = opened(steps, position)
  const onward = next[ways[0]!.to]!.ways.filter((way) => way.to > position)
  next[from] = { ...next[from]!, ways: [...next[from]!.ways.map((way) => ({ if: '', ...way })), { to: position, if: '' }] }
  next.splice(position, 0, { ...step, ways: onward.map((way) => ({ ...way })) })
  return next
}

/** Whether the ways from `from` get to `to`. */
const reaches = (steps: Step[], from: number, to: number): boolean => from === to || steps[from]!.ways.some((way) => way.to <= to && reaches(steps, way.to, to))

/** Takes a step out: whoever led to it leads where it did. Of steps at once, the others are enough
 * where they get there too. */
export function removeStep(steps: Step[], gone: number): Step[] {
  const onward = steps[gone]!.ways
  const around = (ways: Way[]): Way[] => {
    const others = ways.filter((way) => way.to !== gone)
    const spare = !chooses(ways) && onward.every((next) => others.some((other) => reaches(steps, other.to, next.to)))
    const led = ways.flatMap((way) => {
      if (way.to !== gone) return [way]
      if (others.length > 0 && spare) return []
      if (onward.length === 1) return [{ ...way, to: onward[0]!.to }]
      return ways.length === 1 ? onward : []
    })
    const once = led.filter((way, index) => led.findIndex((other) => other.to === way.to) === index)
    return shifted(once.slice(0, chooses(once) ? MOST_CHOICES : MOST_AT_ONCE), gone + 1, -1)
  }
  return steps
    .filter((_, position) => position !== gone)
    .map((step) => sending({ ...step, ways: around(step.ways) }, (to) => (to === gone ? undefined : to > gone ? to - 1 : to)))
}

/** Changes what two steps do, leaving the ways where they are. */
export function swapSteps(steps: Step[], a: number, b: number): Step[] {
  const swapped = (to: number) => (to === a ? b : to === b ? a : to)
  return steps.map((step, position) => sending({ ...steps[swapped(position)]!, ways: step.ways }, swapped))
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

/** The steps that begin at once after one, where they are drawn inside one box. */
export type Group = { from: number; members: number[]; to?: number }

/** A group is all of one column and reached only by the step that began it. `to` is where all of its
 * steps lead, when that is one same step. */
export function groupsOf(steps: { ways: Way[] }[], columns = columnsOf(steps)): Group[] {
  return steps.flatMap(({ ways }, from): Group[] => {
    if (ways.length < 2 || chooses(ways)) return []
    const members = ways.map((way) => way.to).sort((a, b) => a - b)
    const column = columns[members[0]!]
    const alone =
      members.every((member) => columns[member] === column && steps.every((step, other) => other === from || step.ways.every((way) => way.to !== member))) &&
      columns.filter((one) => one === column).length === members.length
    if (!alone) return []
    const onward = members.map((member) => steps[member]!.ways)
    const to = onward[0]![0]?.to
    const meet = to !== undefined && onward.every((led) => led.length === 1 && led[0]!.to === to)
    return [{ from, members, ...(meet && { to }) }]
  })
}

/** How many steps at once a step waits for: those of the group that leads to it. */
export const awaitedBy = (steps: { ways: Way[] }[], step: number): number | undefined => groupsOf(steps).find((group) => group.to === step)?.members.length
