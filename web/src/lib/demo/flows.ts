/** The flows of the demo, and what asking about them does there. A run stands at the first step
 * that waits for the person, or else at the first. */
import { nextInLine } from '../../flows/path'
import type { Flow, FlowQuestion, FlowRun } from '../protocol'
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

export function changeFlows(list: Flow[], question: FlowQuestion): Flow[] {
  if (question.type === 'flows') return list
  if (question.type === 'removeFlow') return without(list, question.id)
  if (question.type === 'acceptFlow') return list.map((one) => (one.id === question.id ? { ...one, proposed: undefined } : one))
  const { id, name, steps } = question
  return replaced(list, { id, projectId: 'agenda', name, steps })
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
