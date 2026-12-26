import { choosable } from '../lib/agents'
import type { Routine, RoutinePlan, When, Workspace } from '../lib/protocol'

/**
 * A plan with a place for each rule, so that one turned on and off again leaves it as it was:
 * what is absent is not sent.
 */
export const withRules = (plan: RoutinePlan): RoutinePlan => ({ ...plan, until: plan.until, onlyNews: plan.onlyNews, check: plan.check, watch: plan.watch, model: plan.model, maxMinutes: plan.maxMinutes, also: plan.also, missed: plan.missed, remember: plan.remember, perDay: plan.perDay, overlap: plan.overlap })

/** What of a routine the person decides, as it is sent back. */
export function planOf({ id, name, agentId, flowId, task, on, when, zone, where, until, onlyNews, ring, check, watch, model, maxMinutes, also, missed, remember, perDay, overlap }: Routine): RoutinePlan {
  const rules = { ...(until && { until }), ...(onlyNews && { onlyNews }), ...(ring && { ring }), ...(check && { check }), ...(watch && { watch }), ...(model && { model }), ...(maxMinutes && { maxMinutes }), ...(also?.length && { also }), ...(missed && { missed }), ...(remember && { remember }), ...(perDay && { perDay }), ...(overlap && { overlap }) }
  return { id, name, agentId, ...(flowId && { flowId }), task, on, when, zone, where, ...rules }
}

const WEEKDAYS = [1, 2, 3, 4, 5]

export const clockWhen = (): Extract<When, { kind: 'clock' }> => ({ kind: 'clock', days: WEEKDAYS, at: '09:00' })

/** A copy to be changed and saved, which begins off. */
export const copyOf = (routine: Routine, id: string, name: string): RoutinePlan => ({ ...planOf(routine), id, name, on: false })

/** A new watch of a price, to be given its page. */
export const newWatch = (workspace: Workspace, id: string): RoutinePlan => ({
  ...newPlan(workspace, id),
  when: { kind: 'every', minutes: 360 },
  onlyNews: true,
  check: { when: 'page_changed', of: '' },
  watch: { kind: 'price' },
})

/** A routine begun elsewhere in the program, which the page of the routines opens as a new one. */
export const handed: { plan?: RoutinePlan } = {}

export function newPlan({ agents }: Workspace, id: string): RoutinePlan {
  return {
    id,
    name: '',
    agentId: choosable(agents)[0]?.id ?? '',
    task: '',
    on: true,
    when: clockWhen(),
    zone: Intl.DateTimeFormat().resolvedOptions().timeZone,
    where: 'same',
  }
}
