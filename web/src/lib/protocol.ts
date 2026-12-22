/** What the server and the screen say to each other. Will be generated from Rust once the server exists. */

export type AgentShape = 'domes' | 'pinwheel' | 'leaf' | 'ring'
export type AgentColor = 'orange' | 'blue' | 'green' | 'violet'

export type Agent = {
  id: string
  name: string
  role: string
  engine: 'claude' | 'codex'
  shape: AgentShape
  color: AgentColor
}

export type ConversationSummary = {
  id: string
  title: string
  agentIds: string[]
  /** The latest thing that happened, ready to be shown. */
  latest: string
  /** Requests in this conversation waiting for the person. */
  waiting: number
}

export type Spend = { usedUsd: number; limitUsd: number }

export type Workspace = {
  project: { name: string; path: string }
  agents: Agent[]
  conversations: ConversationSummary[]
  spend: Spend
  /** Agents working right now, in any conversation. */
  live: { conversationId: string; activity: Activity }[]
}

export type Step = {
  id: string
  label: string
  status: 'running' | 'done' | 'failed'
  tookMs?: number
  added?: number
  removed?: number
}

export type Answer = 'once' | 'always' | 'refuse'

export type Approval = {
  id: string
  title: string
  consequence: string
  command: string
}

export type Message = {
  id: string
  /** Absent when the person wrote it. */
  agentId?: string
  /** Unix time in milliseconds. */
  at: number
  text: string
  steps?: Step[]
  approval?: Approval
  /** Still being written. */
  open?: boolean
}

/** What one agent is doing in a conversation. An agent with nothing to show has no activity. */
export type Activity = { agentId: string } & (
  | { state: 'working'; since: number; detail: string; task?: string }
  | { state: 'queued'; position: number; afterAgentId: string }
  | { state: 'waiting'; detail: string; messageId: string }
  | { state: 'done'; tookMs: number }
  | { state: 'stopped' }
  | { state: 'failed'; reason: string; fix: 'connect' | 'retry' }
  | { state: 'limit'; usedUsd: number; limitUsd: number }
)

export type DiffLine = { number: number; kind: 'same' | 'added' | 'removed'; text: string }

export type FileChange = { path: string; added: number; removed: number; lines: DiffLine[] }

export type Changes = {
  agentId: string
  branch: string
  files: FileChange[]
  testsPassed?: number
  reviews: { agentId: string; text: string }[]
  /** The message holding the request to send these changes, while it waits. */
  approvalMessageId?: string
}

export type Attachment = { id: string; name: string; bytes: number; kind: 'image' | 'text' }

export type Conversation = {
  id: string
  title: string
  agentIds: string[]
  /** Only the latest messages. `hasOlder` says whether there are more before them. */
  messages: Message[]
  hasOlder: boolean
  activities: Activity[]
  changes?: Changes
  attachments: Attachment[]
}

export type Link = { state: 'online' } | { state: 'offline'; retryAt: number }

export type ServerEvent =
  | { type: 'link'; link: Link }
  | { type: 'workspace'; workspace: Workspace }
  | { type: 'conversation'; conversation: Conversation }
  | { type: 'team'; conversationId: string; agentIds: string[] }
  | { type: 'message'; conversationId: string; message: Message }
  | { type: 'text'; conversationId: string; messageId: string; text: string }
  | { type: 'step'; conversationId: string; messageId: string; step: Step }
  | { type: 'approval'; conversationId: string; messageId: string; approval: Approval }
  | { type: 'answered'; conversationId: string; messageId: string; answer: Answer }
  | { type: 'closed'; conversationId: string; messageId: string }
  | { type: 'activity'; conversationId: string; activity: Activity }
  | { type: 'idle'; conversationId: string; agentId: string }
  | { type: 'changes'; conversationId: string; changes?: Changes }
  | { type: 'attachments'; conversationId: string; attachments: Attachment[] }

/** The way to the server. The screen never waits on a command: what happened comes back as events. */
export interface Connection {
  start(onEvent: (event: ServerEvent) => void): void
  open(conversationId: string): void
  older(conversationId: string, beforeMessageId: string): Promise<{ messages: Message[]; hasOlder: boolean }>
  create(conversationId: string, agentIds: string[], message: Message): void
  send(conversationId: string, message: Message): void
  answer(conversationId: string, messageId: string, answer: Answer): void
  stop(conversationId: string, agentId: string): void
  resume(conversationId: string, agentId: string): void
  attach(conversationId: string, files: File[]): void
  wholeFile(conversationId: string, path: string): Promise<DiffLine[]>
}
