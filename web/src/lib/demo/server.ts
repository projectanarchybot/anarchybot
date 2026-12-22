import { choosable } from '../agents'
import { begin } from '../begin'
import { parentFolder } from '../folders'
import type {
  Activity,
  Agent,
  Answer,
  Attachment,
  Connection,
  Conversation,
  ConversationSummary,
  DiffLine,
  Folder,
  Message,
  Profile,
  Question,
  ReplyTo,
  ServerEvent,
  Workspace,
} from '../protocol'
import {
  conversations,
  elsewhere,
  folders,
  hostile,
  LOCKED_FOLDER,
  olderThan,
  pix,
  profileOf,
  replies,
  states,
  wholeFile,
  workspace,
} from './data'

/** `live` keeps going by itself. The others stand still, to be looked at and measured. */
export type Scene = 'live' | 'still' | 'states' | 'offline' | 'hostile'

type Turn = { conversationId: string; agentId: string; text: string }

/** Plays the part of the server inside the page, to show and measure the screen without one. */
export class DemoServer implements Connection {
  #scene: Scene
  #emit: (event: ServerEvent) => void = () => {}
  #workspace: Workspace = workspace
  #conversations: Map<string, Conversation>
  /** What each conversation still has to answer. The first turn is the one running. */
  #turns = new Map<string, Turn[]>()
  #running = new Map<string, { agentId: string; since: number; end: () => void }>()
  #profiles = new Map<string, Profile>()
  /** Conversations of the projects not on screen. */
  #elsewhere = new Map(Object.entries(elsewhere))
  #ids = 0

  constructor(scene: Scene) {
    this.#scene = scene
    const list = scene === 'states' ? [states, ...conversations.slice(1)] : scene === 'hostile' ? [{ ...hostile, id: pix.id }] : conversations
    this.#conversations = new Map(list.map((conversation) => [conversation.id, conversation]))
  }

  start(onEvent: (event: ServerEvent) => void): void {
    this.#emit = onEvent
    onEvent({ type: 'workspace', workspace: this.#workspace })
    if (this.#scene === 'offline') onEvent({ type: 'link', link: { state: 'offline', retryAt: Date.now() + 3000 } })
  }

  open(id: string): void {
    const conversation = this.#conversations.get(id)
    if (!conversation) return
    this.#emit({ type: 'conversation', conversation })
    if (id === pix.id && this.#scene === 'live') this.#finishReview()
  }

  async ask<Q extends Question>(question: Q): Promise<ReplyTo<Q['type']>> {
    return this.#respond(question) as ReplyTo<Q['type']>
  }

  /** What each question gets back. Refusals are thrown, in the words of the server. */
  #respond(question: Question): unknown {
    switch (question.type) {
      case 'older':
        return olderThan(question.before)
      case 'folders':
        return { path: question.path, folders: this.#folders(question.path) }
      case 'addProject':
        return this.#addProject(question.path)
      case 'project':
        return this.#showProject(question.projectId)
      case 'profile':
        return this.#profile(question.agentId)
      case 'createAgent':
      case 'updateAgent':
        return this.#keepAgent(question.agentId, question.profile)
      case 'removeAgent':
        return this.#setWorkspace({
          agents: this.#workspace.agents.map((agent) => (agent.id === question.agentId ? { ...agent, removed: true } : agent)),
        })
    }
  }

  #folders(path: string): Folder[] {
    const slash = path.lastIndexOf('/')
    const wanted = path.slice(slash + 1)
    const inside = folders[path.slice(0, Math.max(0, slash))] ?? []
    return inside
      .filter((folder) => folder.name.startsWith(wanted))
      .map((folder) => ({ ...folder, projectId: this.#projectAt(folder.path)?.id }))
  }

  #projectAt(path: string) {
    return this.#workspace.projects.find((project) => project.path === path)
  }

  #addProject(path: string): string {
    const known = this.#projectAt(path)
    if (known) return known.id
    if (path === LOCKED_FOLDER || !folders[parentFolder(path)]?.some((folder) => folder.path === path)) {
      throw new Error('the folder cannot be read')
    }
    const id = this.#newId()
    const name = path.slice(path.lastIndexOf('/') + 1)
    this.#elsewhere.set(id, [])
    this.#setWorkspace({ projects: [...this.#workspace.projects, { id, name, path, conversations: 0 }] })
    return id
  }

  #showProject(id: string): void {
    const { project, projects, conversations } = this.#workspace
    const next = projects.find((one) => one.id === id)
    if (!next) throw new Error('there is no such project')
    if (project) this.#elsewhere.set(project.id, conversations)
    this.#setWorkspace({ project: next, conversations: this.#elsewhere.get(id) ?? [] })
  }

  #profile(agentId: string): Profile {
    const agent = this.#workspace.agents.find((one) => one.id === agentId)
    if (!agent) throw new Error('there is no such agent')
    return this.#profiles.get(agentId) ?? profileOf(agent)
  }

  #keepAgent(id: string, profile: Profile): void {
    const { agents } = this.#workspace
    if (choosable(agents).some((other) => other.id !== id && other.name === profile.name)) {
      throw new Error('this name or folder is already taken')
    }
    this.#profiles.set(id, profile)
    const { name, role, engine, model, shape, color, limitUsd } = profile
    const known = agents.find((agent) => agent.id === id)
    const next: Agent = { ...known, id, name, role, engine, model, shape, color, limitUsd }
    this.#setWorkspace({ agents: known ? agents.map((agent) => (agent.id === id ? next : agent)) : [...agents, next] })
  }

  create(id: string, agentIds: string[], message: Message, files: File[] = []): void {
    const conversation = begin(id, agentIds, message)
    this.#conversations.set(id, conversation)
    if (files.length > 0) this.attach(id, files)
    this.#setWorkspace({
      conversations: [{ id, title: conversation.title, agentIds, latest: message.text, waiting: 0 }, ...this.#workspace.conversations],
      projects: this.#workspace.projects.map((one) =>
        one.id === this.#workspace.project?.id ? { ...one, conversations: one.conversations + 1 } : one,
      ),
    })
    this.#reply(id, message)
  }

  send(id: string, message: Message): void {
    this.#emit({ type: 'message', conversationId: id, message })
    this.#reply(id, message)
  }

  answer(conversationId: string, messageId: string, answer: Answer): void {
    const conversation = this.#conversations.get(conversationId)
    const { approval, agentId } = conversation?.messages.find((message) => message.id === messageId) ?? {}
    if (!conversation || !approval || !agentId) return
    setTimeout(() => {
      const refused = answer === 'refuse'
      this.#emit({ type: 'answered', conversationId, messageId, answer })
      this.#emit({
        type: 'step',
        conversationId,
        messageId,
        step: { id: approval.id, label: approval.command, status: refused ? 'failed' : 'done', ...(refused ? {} : { tookMs: 1400 }) },
      })
      this.#setActivity(conversationId, agentId)
      if (conversation.changes) {
        const { approvalMessageId: _, ...changes } = conversation.changes
        this.#emit({ type: 'changes', conversationId, changes })
      }
      this.#setSummary(conversationId, { waiting: 0 })
      this.#queue({
        conversationId,
        agentId,
        text: refused ? 'Certo, não fiz. O que você quer mudar antes?' : 'Pronto. Deu certo e nada mais mudou no projeto.',
      })
    }, 700)
  }

  stop(conversationId: string, agentId: string): void {
    this.#running.get(conversationId)?.end()
    this.#setActivity(conversationId, agentId, { agentId, state: 'stopped' })
    this.#next(conversationId)
  }

  resume(conversationId: string, agentId: string): void {
    this.#queue({ conversationId, agentId, text: 'Continuando de onde parei. Falta só rodar os testes de novo.' })
  }

  removeAttachment(conversationId: string, id: string): void {
    this.#setAttachments(conversationId, (attachments) => attachments.filter((one) => one.id !== id))
  }

  attach(conversationId: string, files: File[]): void {
    const added = files.map((file) => ({
      id: this.#newId(),
      name: file.name,
      bytes: file.size,
      kind: file.type.startsWith('image/') ? ('image' as const) : ('text' as const),
    }))
    this.#setAttachments(conversationId, (attachments) => [...attachments, ...added])
  }

  #setAttachments(conversationId: string, change: (attachments: Attachment[]) => Attachment[]): void {
    const conversation = this.#conversations.get(conversationId)
    if (!conversation) return
    const attachments = change(conversation.attachments ?? [])
    this.#conversations.set(conversationId, { ...conversation, attachments })
    this.#emit({ type: 'attachments', conversationId, attachments })
  }

  async wholeFile(): Promise<DiffLine[]> {
    return wholeFile
  }

  #finishReview(): void {
    this.#write(
      { conversationId: pix.id, agentId: 'ivo', text: 'o valor novo gera outra chave.\n\nGera, sim: a chave junta o pedido e o valor. Pode enviar.' },
      'pix-3',
      46_000,
    )
  }

  #reply(conversationId: string, message: Message): void {
    const conversation = this.#conversations.get(conversationId)
    if (!conversation) return
    const called = choosable(this.#workspace.agents)
      .filter((agent) => message.text.includes(`@${agent.name}`))
      .map((agent) => agent.id)
    const agentIds = [...new Set([...conversation.agentIds, ...called])]
    if (agentIds.length > conversation.agentIds.length) {
      this.#conversations.set(conversationId, { ...conversation, agentIds })
      this.#emit({ type: 'team', conversationId, agentIds })
      this.#setSummary(conversationId, { agentIds })
    }
    const answering = called.length > 0 ? called : conversation.agentIds.slice(0, 1)
    for (const agentId of answering) this.#queue({ conversationId, agentId, text: replies[agentId] ?? 'Certo.' })
  }

  #queue(turn: Turn): void {
    const turns = this.#turns.get(turn.conversationId) ?? []
    this.#turns.set(turn.conversationId, [...turns, turn])
    if (this.#running.has(turn.conversationId)) this.#showQueue(turn.conversationId)
    else this.#next(turn.conversationId)
  }

  #next(conversationId: string): void {
    const [turn, ...rest] = this.#turns.get(conversationId) ?? []
    this.#turns.set(conversationId, rest)
    if (!turn) return
    const id = this.#newId()
    this.#emit({
      type: 'message',
      conversationId,
      message: { id, agentId: turn.agentId, at: Date.now(), text: '', open: true },
    })
    this.#setActivity(conversationId, turn.agentId, { agentId: turn.agentId, state: 'working', since: Date.now() })
    this.#write(turn, id, 0)
    this.#showQueue(conversationId)
  }

  #showQueue(conversationId: string): void {
    let before = this.#running.get(conversationId)?.agentId
    const seen = new Set([before])
    this.#turns.get(conversationId)?.forEach(({ agentId }, index) => {
      if (before && !seen.has(agentId)) {
        this.#setActivity(conversationId, agentId, { agentId, state: 'queued', position: index + 2, afterAgentId: before })
      }
      seen.add(agentId)
      before = agentId
    })
  }

  /** Lets the text out in small pieces, at about the pace of a fast model. */
  #write(turn: Turn, messageId: string, alreadyMs: number): void {
    const { conversationId, agentId, text } = turn
    const started = Date.now() - alreadyMs
    let at = 0
    const timer = setInterval(() => {
      if (at >= text.length) {
        end()
        this.#setActivity(conversationId, agentId, { agentId, state: 'done', tookMs: Date.now() - started })
        this.#next(conversationId)
        return
      }
      this.#emit({ type: 'text', conversationId, messageId, text: text.slice(at, at + 4) })
      at += 4
    }, 24)
    const end = () => {
      clearInterval(timer)
      this.#running.delete(conversationId)
      this.#showLive()
      this.#emit({ type: 'closed', conversationId, messageId })
    }
    this.#running.set(conversationId, { agentId, since: started, end })
    this.#showLive()
  }

  #showLive(): void {
    const live = [...this.#running].map(([conversationId, { agentId, since }]) => ({
      conversationId,
      activity: { agentId, state: 'working' as const, since },
    }))
    this.#setWorkspace({ live })
  }

  /** Like the server, tells the whole list. `done` is told once and not kept. */
  #setActivity(conversationId: string, agentId: string, next?: Activity): void {
    const conversation = this.#conversations.get(conversationId)
    if (!conversation) return
    const others = conversation.activities.filter((one) => one.agentId !== agentId && one.state !== 'done')
    const activities = next ? [...others, next] : others
    this.#conversations.set(conversationId, { ...conversation, activities })
    this.#emit({ type: 'activities', conversationId, activities })
  }

  #setSummary(conversationId: string, change: Partial<ConversationSummary>): void {
    this.#setWorkspace({
      conversations: this.#workspace.conversations.map((one) => (one.id === conversationId ? { ...one, ...change } : one)),
    })
  }

  #setWorkspace(change: Partial<Workspace>): void {
    this.#workspace = { ...this.#workspace, ...change }
    this.#emit({ type: 'workspace', workspace: this.#workspace })
  }

  #newId(): string {
    return `demo-${++this.#ids}`
  }
}

const SCENES: readonly Scene[] = ['live', 'still', 'states', 'offline', 'hostile']

export function readScene(wanted: string): Scene {
  return SCENES.find((scene) => scene === wanted) ?? 'live'
}
