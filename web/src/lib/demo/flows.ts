/** The flows of the demo, and what asking about them does there. A run stands at the first step
 * that waits for the person, or else at the first. */
import { nextInLine } from '../../flows/path'
import type { Batch, Flow, FlowQuestion, FlowRun, FlowSources, FlowVersion, RunQuestion, RunStep } from '../protocol'
import { replaced, without } from './settings'

export const demoFlows: Flow[] = [
  {
    id: 'publicar',
    projectId: 'agenda',
    name: 'Publicar mudança',
    steps: [
      { agentId: 'nina', task: 'Implementar o pedido', wait: false },
      { agentId: 'ivo', task: 'Revisar o que mudou', wait: false },
      { agentId: 'dora', task: 'Publicar a versão', wait: true },
    ],
  },
  {
    id: 'semana',
    projectId: 'agenda',
    name: 'Semana em ordem',
    proposed: true,
    steps: [
      { agentId: 'ivo', title: 'Ler o que chegou', task: 'Leia o que chegou e separe o que pede resposta.', wait: false },
      { title: 'Escolher o que responder', task: 'Escolha o que responder hoje.', wait: false },
    ],
  },
]

/** The versions of each flow, the latest first. */
export type Versions = Map<string, FlowVersion[]>

/** The versions of a flow: those kept, or else the one it is now. */
export function versionsOf(versions: Versions, flow: Flow): FlowVersion[] {
  const { name, steps, onFail } = flow
  return versions.get(flow.id) ?? [{ number: 1, at: Date.now(), mine: true, name, steps, onFail }]
}

function keep(versions: Versions, flow: Flow): Flow {
  const kept = versions.get(flow.id) ?? []
  const { name, steps, onFail } = flow
  versions.set(flow.id, [{ number: (kept[0]?.number ?? 0) + 1, at: Date.now(), mine: true, name, steps, onFail }, ...kept])
  return flow
}

export function changeFlows(list: Flow[], question: FlowQuestion, versions: Versions): Flow[] {
  if (question.type === 'flows') return list
  if (question.type === 'removeFlow') return without(list, question.id)
  if (question.type === 'pauseFlow') return list.map((one) => (one.id === question.id ? { ...one, paused: question.paused || undefined } : one))
  if (question.type === 'acceptFlow') return list.map((one) => (one.id === question.id ? { ...one, proposed: undefined } : one))
  const known = list.find((one) => one.id === question.id)
  if (known && !versions.has(known.id)) keep(versions, known)
  if (question.type === 'restoreFlow') {
    const old = versions.get(question.id)?.find((one) => one.number === question.number)
    if (!known || !old) return list
    return replaced(list, keep(versions, { ...known, name: old.name, steps: old.steps, onFail: old.onFail }))
  }
  const { id, name, steps, onFail } = question
  return replaced(list, keep(versions, { id, projectId: known?.projectId ?? 'agenda', name, steps, onFail }))
}

export const demoSources: FlowSources = {
  tables: [{ id: 'clientes', agentId: 'dora', name: 'Clientes de dezembro', rows: 24 }],
  lists: [],
  costUsd: 0.8 / 24,
}

/** What the person does with a step that failed or is late. */
export function mended(runs: FlowRun[], { runId, step, mend }: Extract<RunQuestion, { type: 'mendStep' }>): FlowRun[] {
  const after = (one: RunStep): RunStep => {
    const { late: _, why: __, tried: ___, ...rest } = one
    if (mend.how === 'more') return rest
    if (mend.how === 'skip') return { ...rest, state: 'done' }
    return { ...rest, state: 'doing', ...(mend.how === 'hand' && { agentId: mend.agentId }) }
  }
  return runs.map((run) => (run.id === runId ? { ...run, state: 'running', steps: run.steps.map((one, position) => (position === step ? after(one) : one)) } : run))
}

export function changeBatches(batches: Batch[], question: Extract<RunQuestion, { type: 'runFlowItems' | 'stopFlowItems' | 'goFlowItems' }>): Batch[] {
  if (question.type !== 'runFlowItems') {
    const state = question.type === 'stopFlowItems' ? 'stopped' : 'running'
    return batches.map((one) => (one.id === question.id ? { ...one, state } : one))
  }
  const { id, flowId, source, atOnce, firstAlone } = question
  const name = source.of === 'table' ? demoSources.tables[0]!.name : source.of === 'list' ? source.list : source.name
  const total = source.of === 'rows' ? source.rows.length : demoSources.tables[0]!.rows
  // Nothing runs here: the first one that goes alone is ready at once, with what the others should cost.
  const first = firstAlone ? { state: 'shown' as const, done: 1, costUsd: total / 30 } : { state: 'running' as const, done: 0 }
  return [...batches, { id, flowId, name, total, passed: 0, failed: 0, atOnce, items: [], ...first }]
}

export function startedRun({ id, name, steps }: Flow, conversationId: string): FlowRun {
  const waits = steps.findIndex((step) => step.wait)
  const at = Math.max(waits, 0)
  return {
    id: `run-${conversationId}`,
    flowId: id,
    conversationId,
    name,
    state: 'running',
    step: at,
    waiting: waits >= 0,
    steps: steps.map((step, index) => {
      const ways = step.ways ?? nextInLine(index, steps.length)
      if (index < at) return { ...step, ways, state: 'done', taken: ways[0]?.to, tookMs: 120_000 }
      return { ...step, ways, state: index > at ? 'next' : waits >= 0 ? 'waiting' : 'doing' }
    }),
  }
}
