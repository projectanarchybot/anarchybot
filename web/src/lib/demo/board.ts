/** The board of the approved drawing, and what asking about the things does to it in the demo. */
import { dateOf } from '../page-format'
import type { Item, ItemInput, ItemQuestion, Request, Stage, Workspace } from '../protocol'
import { at, DAY } from './data'
import { dayWorkspace } from './day'
import { replaced, without } from './settings'

const PAGE = 100
const zone = Intl.DateTimeFormat().resolvedOptions().timeZone
const inDays = (days: number): string => dateOf(Date.now() + days * DAY)

/** A thing as the server tells it. */
export function thing(id: string, title: string, more: Partial<Item> = {}): Item {
  return {
    id,
    kind: 'task',
    title,
    list: '',
    text: '',
    data: {},
    zone,
    insist: false,
    version: 1,
    madeBy: 'owner',
    createdAt: at(8, 0),
    changedAt: at(8, 0),
    ...more,
  }
}

const card = (id: string, title: string, stage: Stage, agentId?: string, more: Partial<Item> = {}): Item =>
  thing(id, title, { stage, agentId, ...more })

const finished = (id: string, title: string, agentId: string, doneAt: number): Item => card(id, title, 'done', agentId, { doneAt })

export const boardItems: Item[] = [
  card('senha', 'Trocar a senha do banco', 'todo'),
  card('bicicleta', 'Ver preço de bicicleta infantil', 'todo', 'rui', { day: inDays(2) }),
  card('vacina', 'Lembrar a vacina do Théo', 'todo', 'nina', { day: inDays(3) }),
  card('roupas', 'Separar roupas para doar', 'todo', 'dora', { day: inDays(4) }),
  card('precos', 'Conferir preços de Recife', 'doing', 'tobias', {
    text: 'Somando hotel e passagem',
    progress: { done: 2, total: 4 },
    conversationId: 'viagem',
  }),
  card('compras', 'Lista de compras', 'doing', 'dora', { text: 'Do cardápio da semana', progress: { done: 2, total: 4 }, conversationId: 'compras' }),
  card('escola', 'Responder a escola', 'waiting', 'ivo', { conversationId: 'escola' }),
  card('almoco', 'Almoço de domingo', 'waiting', 'nina', { conversationId: 'almoco' }),
  finished('dentista', 'Marcar o dentista', 'nina', at(9, 10)),
  finished('cardapio', 'Cardápio da semana', 'dora', at(9, 20)),
  finished('hoteis', 'Comparar 6 hotéis', 'rui', at(9, 14)),
  finished('agua', 'Pagar a conta de água', 'tobias', at(9, 0) - DAY),
  finished('remedio', 'Pedir o remédio da mãe', 'nina', at(8, 40) - DAY),
  finished('passagens', 'Ver as passagens de janeiro', 'rui', at(8, 30) - DAY),
  finished('feira', 'Anotar o que faltou da feira', 'dora', at(8, 20) - DAY),
  finished('contas', 'Separar os recibos do mês', 'tobias', at(8, 10) - DAY),
  finished('mensagem', 'Responder o condomínio', 'ivo', at(8, 0) - DAY),
]

/** More cards than any screen shows, to see that only what is seen is drawn. */
export const crowdItems: Item[] = Array.from({ length: 500 }, (_, at) => card(`muitas-${at}`, `Tarefa ${at + 1}`, 'todo'))

const request = (
  id: string,
  conversationId: string,
  title: string,
  agentId: string,
  approval: Omit<Request['approval'], 'id' | 'expiresAt'>,
): Request => ({
  conversationId,
  projectId: 'casa',
  title,
  messageId: `${conversationId}-pedido`,
  agentId,
  at: at(9, 32),
  approval: { id, expiresAt: Date.now() + 40 * 60_000, ...approval },
})

/** The day of the drawings with both requests of the board, and each bot at work for as long as it shows. */
export const boardWorkspace: Workspace = {
  ...dayWorkspace,
  requests: [
    request('escola-envio', 'escola', 'Responder a escola', 'ivo', {
      kind: 'press',
      target: 'Para a escola do Théo',
      command: 'Bom dia! Confirmo a presença do Théo no passeio de quinta.',
      reason: 'A resposta está escrita.',
    }),
    request('almoco-hora', 'almoco', 'Almoço de domingo', 'nina', { kind: 'step', target: '', reason: 'Às 12:30 ou às 13:00?' }),
  ],
  live: [
    { conversationId: 'viagem', activity: { agentId: 'tobias', state: 'working', writing: true, since: Date.now() - 46_000 } },
    { conversationId: 'compras', activity: { agentId: 'dora', state: 'working', writing: true, since: Date.now() - 130_000 } },
  ],
}

type Questions = Extract<ItemQuestion, { type: 'items' | 'saveItem' | 'moveItem' | 'finishItem' | 'removeItem' }>

/** The things kept by the demo. */
export class DemoBoard {
  #items: Item[]
  #nameOf: (name: string) => string | undefined

  constructor(items: Item[], nameOf: (name: string) => string | undefined) {
    this.#items = items
    this.#nameOf = nameOf
  }

  find(id: string): Item | undefined {
    return this.#items.find((one) => one.id === id)
  }

  /** The tasks still to do, on the board or not. */
  tasks(): Item[] {
    return this.#items.filter((one) => one.kind === 'task' && one.doneAt === undefined)
  }

  /** The things with a date in these days. */
  dated(from: string, to: string): Item[] {
    return this.#items.filter((one) => one.day !== undefined && one.day >= from && one.day <= to && one.doneAt === undefined)
  }

  /** The cards of a stage, as the server gives them: in their order. */
  list({ stage, agentId, doneSince, page = 0 }: Extract<ItemQuestion, { type: 'items' }>): Item[] {
    return this.#items
      .filter(
        (one) =>
          one.parent === undefined &&
          one.stage === stage &&
          (agentId === undefined || one.agentId === agentId) &&
          (doneSince === undefined || (one.doneAt ?? 0) >= doneSince),
      )
      .slice(page * PAGE, (page + 1) * PAGE)
  }

  /** The parts of the tasks. */
  parts(): Item[] {
    return this.#items.filter((one) => one.parent !== undefined)
  }

  change(question: Exclude<Questions, { type: 'items' }>): Item | undefined {
    switch (question.type) {
      case 'saveItem':
        return this.#save(question.item)
      case 'moveItem':
        this.#move(question.id, question.stage, question.before)
        return
      case 'finishItem':
        this.#move(question.id, question.done ? 'done' : 'todo')
        return
      case 'removeItem':
        this.#items = without(this.#items, question.id)
    }
  }

  /** Puts a card in the hands of its bot, in a conversation made for it. */
  start(id: string, conversationId: string, agentId: string): Item | undefined {
    this.#move(id, 'doing')
    return this.#keep(id, { conversationId, agentId })
  }

  #save(input: ItemInput): Item {
    const known = input.id === undefined ? undefined : this.find(input.id)
    const id = input.id ?? `item-${this.#items.length + 1}`
    const agentId = input.agent === undefined ? known?.agentId : this.#nameOf(input.agent)
    const day = input.date === undefined ? known?.day : input.date || undefined
    const next = {
      ...(known ?? card(id, '', 'todo')),
      ...(input.title !== undefined && { title: input.title }),
      ...(input.text !== undefined && { text: input.text }),
      agentId,
      ...(input.priority !== undefined && { priority: input.priority }),
      ...(input.partOf !== undefined && { parent: input.partOf }),
      ...(input.waitsFor !== undefined && { waitsFor: input.waitsFor || undefined }),
      ...(input.proposed !== undefined && { proposed: input.proposed }),
      day: day?.slice(0, 10),
      dueAt: day?.includes('T') ? new Date(day).getTime() : input.date === undefined ? known?.dueAt : undefined,
      version: (known?.version ?? 0) + 1,
    }
    this.#items = replaced(this.#items, next)
    return next
  }

  #keep(id: string, change: Partial<Item>): Item | undefined {
    const item = this.find(id)
    if (!item) return undefined
    const next = { ...item, ...change, version: item.version + 1 }
    this.#items = replaced(this.#items, next)
    return next
  }

  #move(id: string, stage: Stage, before?: string): void {
    const item = this.find(id)
    if (!item) return
    const next = { ...item, stage, doneAt: stage === 'done' ? (item.doneAt ?? Date.now()) : undefined, version: item.version + 1 }
    const rest = without(this.#items, id)
    const at = before === undefined ? -1 : rest.findIndex((one) => one.id === before)
    this.#items = at < 0 ? [...rest, next] : rest.toSpliced(at, 0, next)
  }
}
