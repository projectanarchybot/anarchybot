import type { Agent, Deed, FilledForm, Question, Rule, Trust } from '../protocol'
import { at, yesterday } from './data'

type Asked = Extract<
  Question,
  { type: 'trust' | 'setTrust' | 'appTools' | 'rules' | 'addRule' | 'removeRule' | 'deeds' | 'undoDeed' | 'writeFrom' }
>

const MINUTE_MS = 60_000

/** Shown as it is written: the drawing says each in its own words. */
const done = (id: string, agentId: string, when: number, title: string, back: Deed['back'], cause?: Deed['cause']): Deed => ({
  id,
  agentId,
  at: when,
  kind: 'said',
  title,
  cause,
  back,
})

/** What the bots did, the rules of the person and what each bot does without asking, as drawn. */
export class DemoTrust {
  /** As drawn: the calendar goes by itself, and the rest as the level of the bot has it. */
  #trust = new Map<string, Trust>()
  #rules: Rule[] = [{ id: 'boss', text: 'Pergunte antes de falar com o meu chefe' }]
  #deeds: Deed[] | undefined
  #ids = 0

  respond(question: Asked, agents: Agent[]): unknown {
    const [first] = agents
    switch (question.type) {
      case 'trust':
        return this.#trust.get(question.agentId) ?? { areas: { calendar: 'does' }, apps: {} }
      case 'appTools':
        return [
          { name: 'generate_image', spends: true },
          { name: 'list_files', spends: false },
        ]
      case 'setTrust':
        this.#trust.set(question.agentId, question.trust)
        return
      case 'rules':
        return this.#rules
      case 'addRule':
        this.#rules = [...this.#rules, { id: `rule-${++this.#ids}`, text: question.text }]
        return
      case 'removeRule':
        this.#rules = this.#rules.filter((one) => one.id !== question.id)
        return
      case 'deeds':
        return this.#done(agents).filter((deed) => !question.agentId || deed.agentId === question.agentId)
      case 'undoDeed':
        this.#deeds = this.#done(agents).flatMap((deed) => {
          if (deed.id !== question.id) return [deed]
          return deed.back === 'forget' ? [] : [{ ...deed, back: 'undone' as const }]
        })
        return
      case 'writeFrom':
        return written(question, agents.find((one) => one.id === 'tobias')?.id ?? first?.id ?? '')
    }
  }

  #done(agents: Agent[]): Deed[] {
    // Not every scene has every bot of the drawing.
    const bot = (id: string) => (agents.some((one) => one.id === id) ? id : (agents[0]?.id ?? ''))
    return (this.#deeds ??= [
      done('1', bot('ivo'), at(10, 42), 'Enviou a resposta à escola', 'never', 'yes'),
      done('2', bot('tobias'), at(9, 15), 'Anotou R$ 32,50 na padaria', 'undo'),
      done('3', bot('ivo'), at(9, 0), 'Arquivou 9 newsletters', 'undo', 'routine'),
      done('4', bot('nina'), yesterday(16) + 30 * MINUTE_MS, 'Mudou o dentista para terça', 'undo', 'yes'),
      done('5', bot('lia'), yesterday(10) + 15 * MINUTE_MS, 'Aprendeu que você quer respostas curtas', 'forget'),
    ])
  }
}

function written({ what, sentence }: Extract<Asked, { type: 'writeFrom' }>, agentId: string): FilledForm {
  if (what === 'routine') {
    const when = { kind: 'clock' as const, days: [5], at: '18:00' }
    return { kind: 'routine', name: 'Conta quanto você gastou na semana', agentId, task: sentence, when }
  }
  const steps = [{ agentId, task: sentence, wait: false }]
  return { kind: 'automation', plan: { id: 'written', name: 'Guardar a nota', event: 'file_arrived', steps, ask: 'outside', on: false } }
}
