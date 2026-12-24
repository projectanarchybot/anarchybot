/** The flow that begins by a form, as the drawing of Formulário shows it, what came through it, and
 * what asking about the form of any flow does. */
import type { Conversation, Flow, FlowForm, FlowFormPlan, FlowFormQuestion, FlowRun, Workspace } from '../protocol'
import { drawnWorkspace } from './drawings'
import { inDays } from './teams'

const CAKE = 'bolo'

const cake: Flow = {
  id: CAKE,
  projectId: 'casa',
  name: 'Pedido de bolo',
  steps: [{ agentId: 'ivo', title: 'Ver a agenda', task: 'Veja na agenda se o dia do pedido está livre.', wait: false }],
}

const plan: FlowFormPlan = {
  title: cake.name,
  line: 'Conte o que precisa. Leva um minuto.',
  perDay: 20,
  questions: [
    { label: 'Seu nome', kind: 'short', required: true },
    { label: 'Para quando', kind: 'day', required: true },
    { label: 'Quantas pessoas', kind: 'number', required: true },
    { label: 'Sabor', kind: 'choice', required: false, options: ['Chocolate', 'Coco', 'Limão'] },
    { label: 'Uma foto de exemplo', kind: 'picture', required: false },
  ],
}

/** An order that has just arrived, for a day of next week or so. */
function arrived(): Conversation {
  const answers = [
    { label: 'Seu nome', kind: 'short', value: 'Bia' },
    { label: 'Para quando', kind: 'day', value: inDays(9) },
    { label: 'Quantas pessoas', kind: 'number', value: '22' },
    { label: 'Sabor', kind: 'choice', value: 'Chocolate' },
  ] as const
  const form = { title: cake.name, from: 'Bia', agentId: 'ivo', answers: [...answers] }
  return { id: CAKE, title: cake.name, agentIds: ['ivo'], hasOlder: false, messages: [{ id: 'bolo-1', at: Date.now(), text: '', form }], activities: [] }
}

const run: FlowRun = {
  id: 'run-bolo',
  flowId: CAKE,
  conversationId: CAKE,
  name: cake.name,
  state: 'running',
  step: 0,
  waiting: false,
  steps: [{ ...cake.steps[0]!, ways: [], state: 'doing' }],
}

export function drawnForm(): { workspace: Workspace; flows: Flow[]; conversations: Conversation[] } {
  const workspace: Workspace = {
    ...drawnWorkspace,
    conversations: [{ id: CAKE, title: cake.name, agentIds: ['ivo'], latest: cake.name }, ...drawnWorkspace.conversations],
    requests: [],
    runs: [run],
  }
  return { workspace, flows: [cake], conversations: [arrived()] }
}

export class DemoForms {
  #forms = new Map<string, FlowForm>()

  /** `drawn`: the flow of the drawing receives already. */
  constructor(drawn: boolean) {
    if (drawn) this.#forms.set(CAKE, { flowId: CAKE, form: plan, receiving: true, link: 'https://anarchy.exemplo.com/f/9kT4mQx2vLd8sWb0', linkable: true })
  }

  answer(question: FlowFormQuestion): FlowForm {
    const known = this.#forms.get(question.id) ?? { flowId: question.id, receiving: false, linkable: true }
    if (question.type === 'flowForm') return known
    const next =
      question.type === 'putFlowForm'
        ? { ...known, form: question.form }
        : question.type === 'switchFlowForm'
          ? { ...known, receiving: question.on, link: known.link ?? this.#link() }
          : { ...known, link: this.#link() }
    this.#forms.set(question.id, next)
    return next
  }

  #links = 0

  #link(): string {
    return `https://anarchy.exemplo.com/f/exemplo${++this.#links}`
  }
}
